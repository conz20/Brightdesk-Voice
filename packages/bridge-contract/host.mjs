import { randomUUID } from "node:crypto";
import { DictationEventStream, validateDictationStartRequest } from "./index.mjs";

import { DICTATION_IPC } from "./channels.mjs";

const MAX_DEVICE_LABEL = 160;
const MAX_SETTLED_SESSIONS = 64;
const HOST_ERROR_CODES = new Set(["permission-denied","no-input-device","device-busy","device-disappeared","unsupported-device-format","unsupported-language","model-unavailable","model-invalid","resource-limit","session-already-active","invalid-session","capture-failed","recognition-failed","shutdown-failed"]);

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

function canonicalLanguageTag(value) {
  if (typeof value !== "string" || value.length === 0 || value.length > 255) return null;
  try { return Intl.getCanonicalLocales(value)[0] ?? null; }
  catch { return null; }
}

function requireTrustedSender(event, predicate) {
  const sender = event?.sender;
  const frame = event?.senderFrame;
  if (!sender || !Number.isSafeInteger(sender.id) || sender.id <= 0 ||
      !frame || frame.isMainFrame !== true) {
    throw safeError("invalid-session");
  }

  let trusted = false;
  try { trusted = predicate(event) === true; }
  catch { /* renderer-controlled IPC must never expose predicate errors */ }
  if (!trusted || sender.isDestroyed?.()) throw safeError("invalid-session");
  return sender;
}

function cleanDevices(devices) {
  if (!Array.isArray(devices)) throw safeError("no-input-device");
  const seen = new Set();
  return devices.map((device) => {
    if (!isRecord(device) ||
        typeof device.deviceId !== "string" || device.deviceId.length === 0 ||
        device.deviceId.length > 256 || seen.has(device.deviceId) ||
        typeof device.label !== "string" || device.label.length > MAX_DEVICE_LABEL ||
        typeof device.isSystemDefault !== "boolean") {
      throw safeError("capture-failed");
    }
    seen.add(device.deviceId);
    return Object.freeze({
      deviceId: device.deviceId,
      label: device.label,
      isSystemDefault: device.isSystemDefault
    });
  });
}

function parseSessionCommand(command) {
  if (!isRecord(command) || Object.keys(command).length !== 1 ||
      !Object.hasOwn(command, "sessionId") ||
      typeof command.sessionId !== "string" || command.sessionId.length === 0 ||
      command.sessionId.length > 128 || /[\u0000-\u001f\u007f]/u.test(command.sessionId)) {
    throw safeError("invalid-session");
  }
  return command.sessionId;
}

/**
 * Register the trusted Electron main-process bridge.
 *
 * The injected engine is the only adapter allowed to touch the Rust/native
 * runtime. It must implement:
 *   listInputDevices(): Promise<Device[]>
 *   start({ sessionId, request, emit }): Promise<void>
 *   stop(sessionId): Promise<void>
 *   cancel(sessionId): Promise<void>
 *
 * No raw audio, native handle, model path or document data crosses this API.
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

  const assertAvailable = () => {
    if (disposed) throw safeError("shutdown-failed");
  };
  const trustedSender = (event) => {
    assertAvailable();
    return requireTrustedSender(event, isTrustedSender);
  };
  const rememberTerminal = (entry, terminalType) => {
    settled.set(entry.sessionId, {
      ownerId: entry.ownerId,
      sender: entry.sender,
      terminalType
    });
    while (settled.size > MAX_SETTLED_SESSIONS) {
      settled.delete(settled.keys().next().value);
    }
  };
  const wasAlreadySettled = (sender, sessionId) => {
    const prior = settled.get(sessionId);
    if (!prior) return false;
    if (prior.ownerId !== sender.id || prior.sender !== sender) {
      throw safeError("invalid-session");
    }
    return true;
  };
  const terminateEntry = (entry, terminalType = "failed") => {
    entry.terminal = true;
    rememberTerminal(entry, terminalType);
    if (active === entry) active = null;
  };
  const sendEvent = (entry, event) => {
    if (active !== entry || entry.terminal) return false;
    const result = entry.stream.accept(event);
    if (!result.accepted) {
      const safeFailure = {
        version: 1,
        sessionId: entry.sessionId,
        eventSequence: entry.stream.lastSequence + 1,
        type: "failed",
        code: "recognition-failed"
      };
      const failureAccepted = entry.stream.accept(safeFailure).accepted;
      terminateEntry(entry, "failed");
      if (failureAccepted) {
        try {
          if (!entry.sender.isDestroyed?.()) {
            entry.sender.send(DICTATION_IPC.event, Object.freeze(safeFailure));
          }
        } catch { /* owner is already unavailable */ }
      }
      void Promise.resolve(engine.cancel(entry.sessionId)).catch(() => {});
      return false;
    }
    if (["stopped", "cancelled", "failed"].includes(event.type)) {
      entry.terminal = true;
      rememberTerminal(entry, event.type);
    }
    try {
      if (!entry.sender.isDestroyed?.()) {
        entry.sender.send(DICTATION_IPC.event, Object.freeze({ ...event }));
      }
    } catch {
      terminateEntry(entry, "cancelled");
      void Promise.resolve(engine.cancel(entry.sessionId)).catch(() => {});
      return false;
    }
    if (entry.terminal && active === entry) active = null;
    return true;
  };
  const assertOwner = (sender, entry, sessionId) => {
    if (!entry || entry.terminal || active !== entry ||
        entry.ownerId !== sender.id || entry.sender !== sender ||
        entry.sessionId !== sessionId) {
      throw safeError("invalid-session");
    }
    return entry;
  };
  const emitFailure = (entry, code) => {
    if (active !== entry || entry.terminal) return;
    sendEvent(entry, {
      version: 1,
      sessionId: entry.sessionId,
      eventSequence: entry.stream.lastSequence + 1,
      type: "failed",
      code
    });
  };

  const handlers = {
    [DICTATION_IPC.listInputDevices]: async (event) => {
      trustedSender(event);
      try { return cleanDevices(await engine.listInputDevices()); }
      catch (error) {
        if (error?.code === "no-input-device") throw safeError("no-input-device");
        throw safeError("capture-failed");
      }
    },

    [DICTATION_IPC.start]: async (event, request) => {
      const sender = trustedSender(event);
      const errors = validateDictationStartRequest(request, { approvedLanguageTags });
      if (errors.length) {
        const canonical = canonicalLanguageTag(request?.languageTag);
        if (canonical && !approvedLanguageTags.has(canonical)) {
          throw safeError("unsupported-language");
        }
        throw safeError("capture-failed");
      }
      if (active && !active.terminal) throw safeError("session-already-active");

      const sessionId = createSessionId();
      if (typeof sessionId !== "string" || sessionId.length === 0 ||
          sessionId.length > 128 || /[\u0000-\u001f\u007f]/u.test(sessionId)) {
        throw safeError("capture-failed");
      }
      if (settled.has(sessionId)) throw safeError("capture-failed");

      const entry = {
        sessionId,
        ownerId: sender.id,
        sender,
        stream: new DictationEventStream(sessionId),
        terminal: false,
        stopping: false,
        cancelling: false
      };
      active = entry;
      try {
        await engine.start({
          sessionId,
          request: Object.freeze({
            languageTag: canonicalLanguageTag(request.languageTag),
            device: Object.freeze({ ...request.device })
          }),
          emit: (nextEvent) => sendEvent(entry, nextEvent)
        });
        if (active !== entry || entry.terminal) throw safeError("capture-failed");
        return Object.freeze({ sessionId });
      } catch (error) {
        const code = HOST_ERROR_CODES.has(error?.code) ? error.code : "capture-failed";
        if (active === entry && !entry.terminal && entry.stream.lastSequence > 0) {
          emitFailure(entry, code);
        } else if (active === entry) {
          terminateEntry(entry, "failed");
        }
        throw safeError(code);
      }
    },

    [DICTATION_IPC.stop]: async (event, command) => {
      const sender = trustedSender(event);
      const sessionId = parseSessionCommand(command);
      if (wasAlreadySettled(sender, sessionId)) return;
      const entry = assertOwner(sender, active, sessionId);
      if (entry.stopping || entry.cancelling) return;
      entry.stopping = true;
      try {
        await engine.stop(sessionId);
        if (active === entry && !entry.terminal) emitFailure(entry, "shutdown-failed");
        if (active === entry && !entry.terminal) throw safeError("shutdown-failed");
      } catch {
        if (active === entry && !entry.terminal) emitFailure(entry, "shutdown-failed");
        throw safeError("shutdown-failed");
      }
    },

    [DICTATION_IPC.cancel]: async (event, command) => {
      const sender = trustedSender(event);
      const sessionId = parseSessionCommand(command);
      if (wasAlreadySettled(sender, sessionId)) return;
      const entry = assertOwner(sender, active, sessionId);
      if (entry.cancelling || entry.stopping) return;
      entry.cancelling = true;
      try {
        await engine.cancel(sessionId);
        if (active === entry && !entry.terminal) {
          sendEvent(entry, {
            version: 1,
            sessionId,
            eventSequence: entry.stream.lastSequence + 1,
            type: "cancelled"
          });
        }
      } catch {
        emitFailure(entry, "shutdown-failed");
        throw safeError("shutdown-failed");
      }
    }
  };

  for (const [channel, handler] of Object.entries(handlers)) {
    ipcMain.handle(channel, handler);
  }

  const cancelOwnedSession = async (webContentsId) => {
    const entry = active;
    if (!entry || entry.ownerId !== webContentsId || entry.terminal) return;
    terminateEntry(entry, "cancelled");
    try { await engine.cancel(entry.sessionId); } catch { /* owner teardown or navigation */ }
  };

  return Object.freeze({
    /** Cancel the session when its owning BrowserWindow/WebContents is destroyed. */
    ownerDestroyed: cancelOwnedSession,

    /** Cancel before the owning main frame leaves its trusted editor document. */
    ownerNavigated: cancelOwnedSession,

    /** Remove handlers and cancel the session during trusted host shutdown. */
    async dispose() {
      if (disposed) return;
      disposed = true;
      for (const channel of Object.keys(handlers)) ipcMain.removeHandler(channel);
      const entry = active;
      if (entry && !entry.terminal) {
        terminateEntry(entry, "cancelled");
        try { await engine.cancel(entry.sessionId); } catch { /* best-effort shutdown */ }
      }
      try { await engine.dispose?.(); } catch { /* best-effort native process shutdown */ }
    }
  });
}
