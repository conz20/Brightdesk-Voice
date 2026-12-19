import { VOICE_CONVERSION_IPC } from "./channels.mjs";
import {
  VoiceConversionEventStream,
  validateVoiceConversionEvent,
  validateVoiceConversionStartRequest,
  VOICE_CONVERSION_ERROR_CODES
} from "./conversion.mjs";

const SAFE_ERRORS = new Set(VOICE_CONVERSION_ERROR_CODES);
const MAX_SETTLED_SESSIONS = 64;
const MAX_ACTIVE_STREAMS = 8;

function validSessionId(sessionId) {
  return typeof sessionId === "string" && sessionId.length > 0 &&
    sessionId.length <= 128 && !/[\u0000-\u001f\u007f/\\]/u.test(sessionId);
}

function validModelId(modelId) {
  return typeof modelId === "string" && /^[a-f0-9]{64}$/u.test(modelId);
}

function command(sessionId) {
  if (!validSessionId(sessionId)) throw new TypeError("invalid conversion session id");
  return Object.freeze({ sessionId });
}

async function invokeSafe(ipcRenderer, channel, ...args) {
  try {
    return await ipcRenderer.invoke(channel, ...args);
  } catch (error) {
    const candidate = typeof error?.code === "string" ? error.code : error?.message;
    const code = SAFE_ERRORS.has(candidate) ? candidate : "conversion-failed";
    const safe = new Error(code);
    safe.code = code;
    throw safe;
  }
}

/** Expose a separate, narrow local voice-conversion API to one product renderer. */
export function exposeVoiceConversionBridge({ contextBridge, ipcRenderer, approvedModelIds }) {
  if (!contextBridge || typeof contextBridge.exposeInMainWorld !== "function" ||
      !ipcRenderer || typeof ipcRenderer.invoke !== "function" ||
      typeof ipcRenderer.on !== "function" || typeof ipcRenderer.removeListener !== "function") {
    throw new TypeError("Electron contextBridge and ipcRenderer APIs are required");
  }
  if (!(approvedModelIds instanceof Set)) {
    throw new TypeError("approvedModelIds must be a locally approved model Set");
  }

  const listeners = new Set();
  const streams = new Map();
  const settledSessions = new Set();
  const settledOrder = [];
  const rememberSettled = (sessionId) => {
    settledSessions.add(sessionId);
    settledOrder.push(sessionId);
    while (settledOrder.length > MAX_SETTLED_SESSIONS) {
      settledSessions.delete(settledOrder.shift());
    }
  };
  let listening = false;

  const dispatch = (_electronEvent, event) => {
    if (validateVoiceConversionEvent(event).length !== 0 ||
        settledSessions.has(event.sessionId)) return;
    let stream = streams.get(event.sessionId);
    if (!stream) {
      if (!["started", "failed"].includes(event.type) || streams.size >= MAX_ACTIVE_STREAMS) return;
      stream = new VoiceConversionEventStream(event.sessionId);
      streams.set(event.sessionId, stream);
    }
    if (!stream.accept(event).accepted) return;

    if (stream.isTerminal) {
      streams.delete(event.sessionId);
      rememberSettled(event.sessionId);
    }
    for (const listener of [...listeners]) {
      try { listener(Object.freeze({ ...event })); } catch { /* isolate renderer listeners */ }
    }
  };

  const bridge = Object.freeze({
    listInputDevices() {
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.listInputDevices);
    },
    listOutputDevices() {
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.listOutputDevices);
    },
    listLocalModels() {
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.listLocalModels);
    },
    approveLocalModel(modelId, consent) {
      if (!validModelId(modelId) || consent === null || typeof consent !== "object" ||
          consent.licenseConfirmed !== true || consent.voicePermissionConfirmed !== true ||
          Object.keys(consent).sort().join(",") !== "licenseConfirmed,voicePermissionConfirmed") {
        return Promise.reject(new TypeError("Both model licence and source-voice permission must be confirmed."));
      }
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.approveLocalModel, Object.freeze({
        modelId,
        licenseConfirmed: true,
        voicePermissionConfirmed: true
      }));
    },
    revokeLocalModel(modelId) {
      if (!validModelId(modelId)) return Promise.reject(new TypeError("invalid local model ID"));
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.revokeLocalModel, Object.freeze({ modelId }));
    },
    start(request) {
      const errors = validateVoiceConversionStartRequest(request, { approvedModelIds });
      if (errors.length) return Promise.reject(new TypeError(errors.join("; ")));
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.start, Object.freeze({
        modelId: request.modelId,
        inputDevice: Object.freeze({ ...request.inputDevice }),
        outputDevice: Object.freeze({ ...request.outputDevice }),
        inputFormat: Object.freeze({ ...request.inputFormat }),
        outputFormat: Object.freeze({ ...request.outputFormat })
      }));
    },
    stop(sessionId) {
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.stop, command(sessionId));
    },
    cancel(sessionId) {
      return invokeSafe(ipcRenderer, VOICE_CONVERSION_IPC.cancel, command(sessionId));
    },
    onEvent(listener) {
      if (typeof listener !== "function") throw new TypeError("listener must be a function");
      listeners.add(listener);
      if (!listening) {
        ipcRenderer.on(VOICE_CONVERSION_IPC.event, dispatch);
        listening = true;
      }
      let subscribed = true;
      return () => {
        if (!subscribed) return;
        subscribed = false;
        listeners.delete(listener);
        if (listeners.size === 0 && listening) {
          ipcRenderer.removeListener(VOICE_CONVERSION_IPC.event, dispatch);
          listening = false;
          streams.clear();
        }
      };
    }
  });

  contextBridge.exposeInMainWorld("brightdeskVoiceConversion", bridge);
  return bridge;
}
