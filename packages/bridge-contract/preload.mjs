import {
  DICTATION_IPC
} from "./channels.mjs";
import {
  DictationEventStream,
  validateDictationEvent,
  validateDictationStartRequest
} from "./index.mjs";

function validSessionId(sessionId) {
  return typeof sessionId === "string" &&
    sessionId.length > 0 && sessionId.length <= 128 &&
    !/[\u0000-\u001f\u007f]/u.test(sessionId);
}

const SAFE_ERROR_CODES = new Set([
  "permission-denied", "no-input-device", "device-busy", "device-disappeared",
  "unsupported-device-format", "unsupported-language", "model-unavailable",
  "model-invalid", "resource-limit", "session-already-active", "invalid-session",
  "capture-failed", "recognition-failed", "shutdown-failed"
]);

async function invokeSafe(ipcRenderer, channel, ...args) {
  try {
    return await ipcRenderer.invoke(channel, ...args);
  } catch (error) {
    const candidate = typeof error?.code === "string" ? error.code : error?.message;
    const code = SAFE_ERROR_CODES.has(candidate) ? candidate : "capture-failed";
    const safe = new Error(code);
    safe.code = code;
    throw safe;
  }
}

function command(sessionId) {
  if (!validSessionId(sessionId)) throw new TypeError("invalid dictation session id");
  return Object.freeze({ sessionId });
}

/**
 * Expose only the typed Dictation API. Call from a product preload with the
 * real Electron contextBridge/ipcRenderer objects; do not expose ipcRenderer.
 */
export function exposeDictationBridge({
  contextBridge,
  ipcRenderer,
  approvedLanguageTags
}) {
  if (!contextBridge || typeof contextBridge.exposeInMainWorld !== "function" ||
      !ipcRenderer || typeof ipcRenderer.invoke !== "function" ||
      typeof ipcRenderer.on !== "function" ||
      typeof ipcRenderer.removeListener !== "function") {
    throw new TypeError("Electron contextBridge and ipcRenderer APIs are required");
  }
  if (!(approvedLanguageTags instanceof Set) || approvedLanguageTags.size === 0) {
    throw new TypeError("a non-empty, locally approved language Set is required");
  }

  const listeners = new Set();
  const streams = new Map();
  const settledSessions = new Set();
  const settledOrder = [];
  const rememberSettled = (sessionId) => {
    settledSessions.add(sessionId);
    settledOrder.push(sessionId);
    while (settledOrder.length > 64) settledSessions.delete(settledOrder.shift());
  };
  let listening = false;

  const dispatch = (_electronEvent, event) => {
    if (validateDictationEvent(event).length !== 0 || settledSessions.has(event.sessionId)) return;
    let stream = streams.get(event.sessionId);
    if (!stream) {
      if (!["started", "failed", "cancelled"].includes(event.type) || streams.size >= 8) return;
      stream = new DictationEventStream(event.sessionId);
      streams.set(event.sessionId, stream);
    }
    if (!stream.accept(event).accepted) return;

    if (stream.isTerminal) {
      streams.delete(event.sessionId);
      rememberSettled(event.sessionId);
    }
    for (const listener of [...listeners]) {
      try { listener(Object.freeze({ ...event })); } catch { /* isolate renderer listener */ }
    }
  };

  const bridge = Object.freeze({
    listInputDevices() {
      return invokeSafe(ipcRenderer, DICTATION_IPC.listInputDevices);
    },
    start(request) {
      const errors = validateDictationStartRequest(request, { approvedLanguageTags });
      if (errors.length) return Promise.reject(new TypeError(errors.join("; ")));
      return invokeSafe(ipcRenderer, DICTATION_IPC.start, Object.freeze({
        languageTag: request.languageTag,
        device: Object.freeze({ ...request.device })
      }));
    },
    stop(sessionId) {
      return invokeSafe(ipcRenderer, DICTATION_IPC.stop, command(sessionId));
    },
    cancel(sessionId) {
      return invokeSafe(ipcRenderer, DICTATION_IPC.cancel, command(sessionId));
    },
    onEvent(listener) {
      if (typeof listener !== "function") throw new TypeError("listener must be a function");
      listeners.add(listener);
      if (!listening) {
        ipcRenderer.on(DICTATION_IPC.event, dispatch);
        listening = true;
      }
      let subscribed = true;
      return () => {
        if (!subscribed) return;
        subscribed = false;
        listeners.delete(listener);
        if (listeners.size === 0 && listening) {
          ipcRenderer.removeListener(DICTATION_IPC.event, dispatch);
          listening = false;
          streams.clear();
        }
      };
    }
  });

  contextBridge.exposeInMainWorld("brightdeskDictation", bridge);
  return bridge;
}
