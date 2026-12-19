import { randomUUID } from "node:crypto";
import {
  VoiceConversionEventStream,
  validateVoiceConversionStartRequest,
  VOICE_CONVERSION_ERROR_CODES
} from "./conversion.mjs";
import { VOICE_CONVERSION_IPC } from "./channels.mjs";

const MAX_DEVICE_COUNT = 64;
const MAX_MODEL_COUNT = 64;
const MAX_SETTLED_SESSIONS = 64;
const SAFE_ERRORS = new Set(VOICE_CONVERSION_ERROR_CODES);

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

function requireTrustedSender(event, predicate) {
  const sender = event?.sender;
  const frame = event?.senderFrame;
  if (!sender || !Number.isSafeInteger(sender.id) || sender.id <= 0 ||
      !frame || frame.isMainFrame !== true) {
    throw safeError("invalid-session");
  }
  let trusted = false;
  try { trusted = predicate(event) === true; } catch { /* fail closed */ }
  if (!trusted || sender.isDestroyed?.()) throw safeError("invalid-session");
  return sender;
}

function cleanDevices(devices) {
  if (!Array.isArray(devices) || devices.length > MAX_DEVICE_COUNT) {
    throw safeError("capture-failed");
  }
  const seen = new Set();
  return devices.map((device) => {
    if (!isRecord(device) ||
        typeof device.deviceId !== "string" || device.deviceId.length === 0 ||
        device.deviceId.length > 256 || /[\u0000-\u001f\u007f]/u.test(device.deviceId) ||
        seen.has(device.deviceId) ||
        typeof device.label !== "string" || device.label.length > 160 ||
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

function cleanModels(models) {
  if (!Array.isArray(models) || models.length > MAX_MODEL_COUNT) throw safeError("model-unavailable");
  const seen = new Set();
  return models.map(model => {
    if (!isRecord(model) ||
        Object.keys(model).sort().join(",") !== "architecture,authorClaim,displayName,featureDims,licenseClaim,modelId,sampleRateHz,sizeBytes,usesF0,version" ||
        typeof model.modelId !== "string" || !/^[a-f0-9]{64}$/u.test(model.modelId) || seen.has(model.modelId) ||
        typeof model.displayName !== "string" || model.displayName.length < 1 || model.displayName.length > 160 ||
        typeof model.architecture !== "string" || model.architecture.length < 1 || model.architecture.length > 64 ||
        typeof model.version !== "string" || model.version.length < 1 || model.version.length > 64 ||
        !Number.isSafeInteger(model.sampleRateHz) || model.sampleRateHz < 8000 || model.sampleRateHz > 192000 ||
        !Number.isSafeInteger(model.featureDims) || model.featureDims < 1 || model.featureDims > 2048 ||
        typeof model.usesF0 !== "boolean" ||
        typeof model.authorClaim !== "string" || model.authorClaim.length > 128 ||
        typeof model.licenseClaim !== "string" || model.licenseClaim.length > 128 ||
        typeof model.sizeBytes !== "number" || !Number.isSafeInteger(model.sizeBytes) ||
        model.sizeBytes < 1 || model.sizeBytes > 17179869184 ||
        [model.displayName, model.architecture, model.version, model.authorClaim, model.licenseClaim]
          .some(value => value.includes("/") || value.includes("\\") || /[\u0000-\u001f\u007f]/u.test(value))) {
      throw safeError("model-unavailable");
    }
    seen.add(model.modelId);
    return Object.freeze({ ...model });
  });
}

function cleanModelLibrary(models) {
  if (!Array.isArray(models) || models.length > MAX_MODEL_COUNT) throw safeError("model-unavailable");
  const baseKeys = "architecture,authorClaim,displayName,featureDims,licenseClaim,modelId,sampleRateHz,sizeBytes,usesF0,version";
  return models.map(value => {
    if (!isRecord(value) || typeof value.approved !== "boolean" ||
        (value.approvedAt !== null &&
          (typeof value.approvedAt !== "string" || !Number.isFinite(Date.parse(value.approvedAt))))) {
      throw safeError("model-unavailable");
    }
    const { approved, approvedAt, ...model } = value;
    if (Object.keys(model).sort().join(",") !== baseKeys) throw safeError("model-unavailable");
    const [clean] = cleanModels([model]);
    if (approved && !approvedAt) throw safeError("model-unavailable");
    if (!approved && approvedAt !== null) throw safeError("model-unavailable");
    return Object.freeze({ ...clean, approved, approvedAt });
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

function mappedError(error, fallback = "conversion-failed") {
  const code = typeof error?.code === "string" ? error.code :
    typeof error?.message === "string" ? error.message : "";
  return SAFE_ERRORS.has(code) ? code : fallback;
}

function registerVoiceConversionIpcHost({
  ipcMain,
  engine,
  isTrustedSender,
  approvedModelIds,
  modelLibrary = null,
  armMicrophone = async () => true,
  createSessionId = randomUUID
}) {
  if (!ipcMain || typeof ipcMain.handle !== "function" ||
      typeof ipcMain.removeHandler !== "function") {
    throw new TypeError("ipcMain handle/removeHandler API is required");
  }
  if (!engine || ![
    "listInputDevices", "listOutputDevices", "listLocalModels", "start", "stop", "cancel"
  ].every((name) => typeof engine[name] === "function")) {
    throw new TypeError("a complete trusted voice-conversion adapter is required");
  }
  if (typeof armMicrophone !== "function") throw new TypeError("armMicrophone must be a trusted main-process function");
  if (typeof isTrustedSender !== "function") {
    throw new TypeError("isTrustedSender is required; renderer IPC is never trusted by default");
  }
  if (!(approvedModelIds instanceof Set)) {
    throw new TypeError("approvedModelIds must be a main-process Set of admitted local model IDs");
  }
  if (modelLibrary !== null &&
      (!["list", "approve", "revoke"].every(name => typeof modelLibrary[name] === "function") ||
       modelLibrary.approvedModelIds !== approvedModelIds)) {
    throw new TypeError("modelLibrary must share the trusted approvedModelIds Set");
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
  const terminateEntry = (entry, terminalType = "failed") => {
    entry.terminal = true;
    rememberTerminal(entry, terminalType);
    if (active === entry) active = null;
  };
  const sendEvent = (entry, event) => {
    if (active !== entry || entry.terminal) return false;
    const result = entry.stream.accept(event);
    if (!result.accepted) {
      const failure = {
        version: 1,
        sessionId: entry.sessionId,
        eventSequence: entry.stream.lastSequence + 1,
        type: "failed",
        code: "conversion-failed"
      };
      const accepted = entry.stream.accept(failure).accepted;
      terminateEntry(entry, "failed");
      if (accepted) {
        try {
          if (!entry.sender.isDestroyed?.()) {
            entry.sender.send(VOICE_CONVERSION_IPC.event, Object.freeze(failure));
          }
        } catch { /* the owning renderer may already be gone */ }
      }
      void Promise.resolve(engine.cancel(entry.sessionId)).catch(() => {});
      return false;
    }

    if (event.type === "stopped" || event.type === "cancelled" || event.type === "failed") {
      entry.terminal = true;
      rememberTerminal(entry, event.type);
    }

    try {
      if (!entry.sender.isDestroyed?.()) {
        entry.sender.send(VOICE_CONVERSION_IPC.event, Object.freeze({ ...event }));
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

  const terminalEvent = (entry, type, code) => {
    const value = {
      version: 1,
      sessionId: entry.sessionId,
      eventSequence: entry.stream.lastSequence + 1,
      type
    };
    if (code) value.code = code;
    sendEvent(entry, value);
  };

  const cancelEntry = async (entry) => {
    if (!entry || entry.terminal || active !== entry || entry.cancelling) return;
    entry.cancelling = true;
    try {
      await engine.cancel(entry.sessionId);
      if (!entry.terminal) terminalEvent(entry, "cancelled");
    } catch (error) {
      if (!entry.terminal) terminalEvent(entry, "failed", mappedError(error));
    }
  };

  const handlers = {
    [VOICE_CONVERSION_IPC.armMicrophone]: async (event) => {
      trustedSender(event);
      let granted = false;
      try { granted = await armMicrophone(event) === true; }
      catch { throw safeError("permission-denied"); }
      if (!granted) throw safeError("permission-denied");
      return Object.freeze({ granted: true });
    },
    [VOICE_CONVERSION_IPC.listInputDevices]: async (event) => {
      trustedSender(event);
      try {
        return cleanDevices(await engine.listInputDevices());
      } catch (error) {
        throw safeError(mappedError(error, "no-input-device"));
      }
    },
    [VOICE_CONVERSION_IPC.listOutputDevices]: async (event) => {
      trustedSender(event);
      try {
        return cleanDevices(await engine.listOutputDevices());
      } catch (error) {
        throw safeError(mappedError(error, "no-output-device"));
      }
    },
    [VOICE_CONVERSION_IPC.listLocalModels]: async (event) => {
      trustedSender(event);
      try {
        const models = modelLibrary
          ? await modelLibrary.list()
          : (await cleanModels(await engine.listLocalModels())).map(model =>
              Object.freeze({ ...model, approved: approvedModelIds.has(model.modelId), approvedAt: null }));
        return cleanModelLibrary(models);
      } catch (error) {
        throw safeError(mappedError(error, "model-unavailable"));
      }
    },
    [VOICE_CONVERSION_IPC.approveLocalModel]: async (event, command) => {
      trustedSender(event);
      if (!modelLibrary) throw safeError("model-unavailable");
      try {
        const result = await modelLibrary.approve(command);
        if (!isRecord(result) || result.approved !== true || typeof result.modelId !== "string") {
          throw safeError("model-unavailable");
        }
        return Object.freeze({ modelId: result.modelId, approved: true });
      } catch (error) {
        throw safeError(mappedError(error, "model-unavailable"));
      }
    },
    [VOICE_CONVERSION_IPC.revokeLocalModel]: async (event, command) => {
      trustedSender(event);
      if (!modelLibrary || !isRecord(command) ||
          Object.keys(command).length !== 1 || typeof command.modelId !== "string") {
        throw safeError("model-unavailable");
      }
      try {
        if (active && !active.terminal && active.modelId === command.modelId) {
          await cancelEntry(active);
        }
        const result = await modelLibrary.revoke(command.modelId);
        return Object.freeze({ modelId: result.modelId, approved: false });
      } catch (error) {
        throw safeError(mappedError(error, "model-unavailable"));
      }
    },
    [VOICE_CONVERSION_IPC.start]: async (event, request) => {
      const sender = trustedSender(event);
      const errors = validateVoiceConversionStartRequest(request, { approvedModelIds });
      if (errors.length) {
        const code = errors.some((value) => value.includes("modelId"))
          ? "model-unavailable"
          : "conversion-failed";
        throw safeError(code);
      }
      if (active && !active.terminal) throw safeError("session-already-active");

      const sessionId = createSessionId();
      if (typeof sessionId !== "string" || sessionId.length === 0 ||
          sessionId.length > 128 || /[\u0000-\u001f\u007f]/u.test(sessionId) ||
          settled.has(sessionId)) {
        throw safeError("conversion-failed");
      }

      const entry = {
        sessionId,
        modelId: request.modelId,
        ownerId: sender.id,
        sender,
        stream: new VoiceConversionEventStream(sessionId),
        terminal: false,
        stopping: false,
        cancelling: false
      };
      active = entry;

      try {
        await engine.start({
          sessionId,
          request: Object.freeze({
            modelId: request.modelId,
            inputDevice: Object.freeze({ ...request.inputDevice }),
            outputDevice: Object.freeze({ ...request.outputDevice }),
            inputFormat: Object.freeze({ ...request.inputFormat }),
            outputFormat: Object.freeze({ ...request.outputFormat })
          }),
          emit: (nextEvent) => sendEvent(entry, nextEvent)
        });

        if (!entry.stream.isStarted && !entry.terminal) {
          terminalEvent(entry, "failed", "conversion-failed");
        }
        if (!entry.stream.isStarted || entry.terminal) throw safeError("conversion-failed");
        return Object.freeze({ sessionId });
      } catch (error) {
        if (!entry.terminal) terminalEvent(entry, "failed", mappedError(error));
        throw safeError(mappedError(error));
      }
    },
    [VOICE_CONVERSION_IPC.stop]: async (event, command) => {
      const sender = trustedSender(event);
      const sessionId = parseSessionCommand(command);
      const entry = assertOwner(sender, active, sessionId);
      if (entry.stopping || entry.cancelling) throw safeError("invalid-session");
      entry.stopping = true;
      try {
        await engine.stop(sessionId);
        if (!entry.terminal) terminalEvent(entry, "stopped");
      } catch (error) {
        if (!entry.terminal) terminalEvent(entry, "failed", mappedError(error));
        throw safeError(mappedError(error));
      }
    },
    [VOICE_CONVERSION_IPC.cancel]: async (event, command) => {
      const sender = trustedSender(event);
      const sessionId = parseSessionCommand(command);
      const entry = assertOwner(sender, active, sessionId);
      if (entry.stopping || entry.cancelling) throw safeError("invalid-session");
      await cancelEntry(entry);
    }
  };

  for (const [channel, handler] of Object.entries(handlers)) ipcMain.handle(channel, handler);

  const ownerGone = async (webContentsId) => {
    if (active?.ownerId === webContentsId) await cancelEntry(active);
  };

  return Object.freeze({
    ownerDestroyed: ownerGone,
    ownerNavigated: ownerGone,
    async dispose() {
      if (disposed) return;
      disposed = true;
      for (const channel of Object.keys(handlers)) ipcMain.removeHandler(channel);
      if (active) await cancelEntry(active);
      await engine.dispose?.();
    }
  });
}

export { registerVoiceConversionIpcHost, VOICE_CONVERSION_IPC };
