import { randomUUID } from "node:crypto";
import {
  DictationEventStream,
  validateDictationEvent,
  validateDictationStartRequest
} from "./index.mjs";

export const DICTATION_IPC = Object.freeze({
  listInputDevices: "brightdesk:dictation:v1:list-input-devices",
  start: "brightdesk:dictation:v1:start",
  stop: "brightdesk:dictation:v1:stop",
  cancel: "brightdesk:dictation:v1:cancel",
  event: "brightdesk:dictation:v1:event"
});

const MAX_DEVICE_LABEL = 160;

function isRecord(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}

function safeError(code) {
  const error = new Error(code);
  error.code = code;
  return error;
}

function requireTrustedSender(event, isTrustedSender) {
  if (!event || !event.sender || !Number.isSafeInteger(event.sender.id) ||
      event.sender.id <= 0 || !isTrustedSender(event)) {
    throw safeError("invalid-session");
  }
  if (event.sender.isDestroyed?.()) throw safeError("invalid-session");
  return event.sender;
}

function cleanDevices(devices) {
  if (!Array.isArray(devices)) throw safeError("no-input-device");
  return devices.map((device) => {
    if (!isRecord(device) ||
        typeof device.deviceId !== "string" ||
        device.deviceId.length === 0 || device.deviceId.length > 256 ||
        typeof device.label !== "string" ||
        device.label.length > MAX_DEVICE_LABEL ||
        typeof device.isSystemDefault !== "boolean") {
      throw safeError("capture-failed");
    }
    return Object.freeze({
      deviceId: device.deviceId,
      label: device.label,
      isSystemDefault: device.isSystemDefault
    });
  });
}

function parseSessionCommand(command) {
  if (!isRecord(command) ||
      Object.keys(command).length !== 1 ||
      !Object.hasOwn(command, "sessionId") ||
      typeof command.sessionId !== "string" ||
      command.sessionId.length === 0 ||
      command.sessionId.length > 128 ||
      /[\u0000-\u001f\u007f]/u.test(command.sessionId)) {
    throw safeError("invalid-session");
  }
  return command.sessionId;
}

/**
 * Register a strict main-process bridge.
 *
 * engine contract:
 *   listInputDevices(): Promise<Device[]>
 *   start({ sessionId, request, emit }): Promise<void>
 *   stop(sessionId): Promise<void>
 *   cancel(sessionId): Promise<void>
 *
 * engine.start/stop/cancel must emit the corresponding validated V1 events.
 * This adapter never transports PCM or document content.
 */
export function registerDictationIpcHost({
  ipcMain,
  engine,
  isTrustedSender,
  approvedLanguageTags,
  createSessionId = randomUUID
}) {
  if (!ipcMain || typeof ipcMain.handle !== "function" ||
      typeof ipcMain.removeHandler !== "function") {
    throw new TypeError("ipcMain handle/removeHandler API is required");
  }
  if (!engine || !["listInputDevices", "start", "stop", "cancel"].every(
    (name) => typeof engine[name] === "function"
  )) {
    throw new TypeError("a complete trusted dictation engine adapter is required");
  }
  if (typeof isTrustedSender !== "function") {
    throw new TypeError("isTrustedSender is required; never trust renderer IPC by default");
  }
  if (!(approvedLanguageTags instanceof Set) || approvedLanguageTags.size === 0) {
    throw new TypeError("a non-empty, locally approved language Set is required");
  }

  let active = null;
  let disposed = false;
  const settled = new Map();

  const rememberTerminal = (entry, terminalType) => {
    settled.set(entry.sessionId, { ownerId: entry.ownerId, sender: entry.sender, terminalType });
    while (settled.size > 64) settled.delete(settled.keys().next().value);
  };

  const wasAlreadySettled = (sender, sessionId) => {
    const previous = settled.get(sessionId);
    if (!previous) return false;
    if (previous.ownerId !== sender.id || previous.sender !== sender) throw safeError("invalid-session");
    return true;
  };

  const assertAvailable = () => {
    if (disposed) throw safeError("shutdown-failed");
  };

  const assertOwner = (event, entry) => {
    const sender = assertTrusted(event);
    if (!entry || entry.terminal || entry.ownerId !== sender.id ||
        entry.sender !== sender || active !== entry) {
      throw safeError("invalid-session");
    }
    return sender;
  };

  const assertTrusted = (event) => {
    assertAvailable();
    return requireTrustedSender(event, isTrustedSender);
  };

  const sendEvent = (entry, event) => {
    if (active !== entry || entry.terminal) return false;
    const validation = entry.stream.accept(event);
    if (!validation.accepted) {
      terminateEntry(entry);
      void Promise.resolve(engine.cancel(entry.sessionId)).catch(() => {});
      return false;
    }
    if (event.type === "stopped" || event.type === "cancelled" || event.type === "failed") {
      entry.terminal = true;
      rememberTerminal(entry, event.type);
    }
    if (!entry.sender.isDestroyed?.()) {
      entry.sender.send(DICTATION_IPC.event, event);
    }
    if (entry.terminal && active === entry) active = null;
    return true;
  };

  const terminateEntry = (entry) => {
    entry.terminal = true;
    if (active === entry) active = null;
  };

  const handlers = {
    [DICTATION_IPC.listInputDevices]: async (event) => {
      assertTrusted(event);
      try {
        return cleanDevices(await engine.listInputDevices());
      } catch {
        throw safeError("capture-failed");
      }
    },

    [DICTATION_IPC.start]: async (event, request) => {
      const sender = assertTrusted(event);
      const errors = validateDictationStartRequest(request, { approvedLanguageTags });
      if (errors.length) {
        if (typeof request?.languageTag === "string" && !approvedLanguageTags.has(request.languageTag)) {
          throw safeError("unsupported-language");
        }
        throw safeError("capture-failed");
      }
      if (active && !active.terminal) throw safeError("session-already-active");

      const sessionId = createSessionId();
      if (typeof sessionId !== "string" || sessionId.length === 0 || sessionId.length > 128) {
        throw safeError("capture-failed");
      }
      const entry = {
        sessionId,
        ownerId: sender.id,
        sender,
        stream: new DictationEventStream(sessionId),
        terminal: false
      };
      active = entry;

      try {
        await engine.start({
          sessionId,
          request: Object.freeze({
            languageTag: request.languageTag,
            device: Object.freeze({ ...request.device })
          }),
          emit: (nextEvent) => sendEvent(entry, nextEvent)
        });
        if (active !== entry || entry.terminal) throw safeError("capture-failed");
        return Object.freeze({ sessionId });
      } catch {
        if (active === entry && entry.stream.lastSequence > 0 && !entry.terminal) {
          sendEvent(entry, {
            version: 1, sessionId, eventSequence: entry.stream.lastSequence + 1,
            type: "failed", code: "capture-failed"
          });
        } else {
          terminateEntry(entry);
        }
        throw safeError("capture-failed");
      }
    },

    [DICTATION_IPC.stop]: async (event, command) => {
      assertTrusted(event);
      const sessionId = parseSessionCommand(command);
      const sender = assertTrusted(event);
      if (wasAlreadySettled(sender, sessionId)) return;
      const sender = assertTrusted(event);
      if (wasAlreadySettled(sender, sessionId)) return;
      const entry = active;
      assertOwner(event, entry);
      if (entry.sessionId !== sessionId) throw safeError("invalid-session");
      if (entry.stopping) return;
      entry.stopping = true;
      try {
        await engine.stop(sessionId);
        if (active === entry && !entry.terminal) throw safeError("shutdown-failed");
      } catch {
        if (active === entry && !entry.terminal) {
          sendEvent(entry, {
            version: 1, sessionId, eventSequence: entry.stream.lastSequence + 1,
            type: "failed", code: "shutdown-failed"
          });
        }
        throw safeError("shutdown-failed");
      }
    },

    [DICTATION_IPC.cancel]: async (event, command) => {
      assertTrusted(event);
      const sessionId = parseSessionCommand(command);
      const entry = active;
      assertOwner(event, entry);
      if (entry.sessionId !== sessionId) throw safeError("invalid-session");
      if (entry.cancelling) return;
      entry.cancelling = true;
      try {
        await engine.cancel(sessionId);
        if (active === entry && !entry.terminal) {
          sendEvent(entry, {
            version: 1, sessionId, eventSequence: entry.stream.lastSequence + 1,
            type: "cancelled"
          });
        }
      } catch {
        if (active === entry && !entry.terminal) {
          sendEvent(entry, {
            version: 1, sessionId, eventSequence: entry.stream.lastSequence + 1,
            type: "failed", code: "shutdown-failed"
          });
        }
        throw safeError("shutdown-failed");
      }
    }
  };

  for (const [channel, handler] of Object.entries(handlers)) ipcMain.handle(channel, handler);

  return Object.freeze({
    /** Cancel the active session if the owning BrowserWindow/WebContents closes or navigates away. */
    async ownerDestroyed(webContentsId) {
      const entry = active;
      if (!entry || entry.ownerId !== webContentsId || entry.terminal) return;
      terminateEntry(entry);
      rememberTerminal(entry, "cancelled");
      try { await engine.cancel(entry.sessionId); } catch { /* host is already tearing down */ }
    },

    /** Remove handlers and cancel the active session during host shutdown. */
    async dispose() {
      if (disposed) return;
      disposed = true;
      for (const channel of Object.keys(handlers)) ipcMain.removeHandler(channel);
      const entry = active;
      terminateEntry(entry);
      if (entry) {
        rememberTerminal(entry, "cancelled");
        try { await engine.cancel(entry.sessionId); } catch { /* shutdown remains best-effort */ }
      }
    }
  });
}
