"use strict";

const { contextBridge, ipcRenderer } = require("electron");

const channels = Object.freeze({
  listInputDevices: "brightdesk:voice-conversion:v1:list-input-devices",
  listOutputDevices: "brightdesk:voice-conversion:v1:list-output-devices",
  listLocalModels: "brightdesk:voice-conversion:v1:list-local-models",
  armMicrophone: "brightdesk:voice-conversion:v1:arm-microphone",
  approveLocalModel: "brightdesk:voice-conversion:v1:approve-local-model",
  revokeLocalModel: "brightdesk:voice-conversion:v1:revoke-local-model",
  start: "brightdesk:voice-conversion:v1:start",
  stop: "brightdesk:voice-conversion:v1:stop",
  cancel: "brightdesk:voice-conversion:v1:cancel",
  event: "brightdesk:voice-conversion:v1:event"
});
const openModelsFolderChannel = "brightdesk:voice-conversion:open-models-folder";
const importLocalModelChannel = "brightdesk:voice-conversion:import-model";
const errors = new Set([
  "permission-denied", "no-input-device", "no-output-device", "device-busy",
  "device-disappeared", "unsupported-device-format", "model-unavailable",
  "model-invalid", "resource-limit", "session-already-active", "invalid-session",
  "capture-failed", "conversion-failed", "render-failed", "shutdown-failed",
  "consent-required"
]);

function isOpaque(value, max = 128) {
  return typeof value === "string" && value.length > 0 && value.length <= max &&
    !/[\u0000-\u001f\u007f/\\]/u.test(value);
}
function validModelId(value) {
  return typeof value === "string" && /^[a-f0-9]{64}$/u.test(value);
}
function safeError(error, fallback = "conversion-failed") {
  // Electron drops error.code and prefixes the message when an invoke handler throws.
  const message = typeof error?.message === "string" ? error.message : "";
  const candidate = errors.has(error?.code)
    ? error.code
    : /(?:^|:\s)([a-z]+(?:-[a-z]+)+)$/u.exec(message)?.[1];
  const code = errors.has(candidate) ? candidate : fallback;
  const value = new Error(code);
  value.code = code;
  return value;
}
async function invoke(channel, ...args) {
  try { return await ipcRenderer.invoke(channel, ...args); }
  catch (error) { throw safeError(error); }
}
function validModelRows(models) {
  const keys = "approved,approvedAt,architecture,authorClaim,displayName,featureDims,licenseClaim,modelId,sampleRateHz,sizeBytes,usesF0,version";
  if (!Array.isArray(models) || models.length > 64) throw new TypeError("invalid local model catalogue");
  return models.map(model => {
    if (model === null || typeof model !== "object" || Array.isArray(model) ||
        Object.keys(model).sort().join(",") !== keys ||
        !validModelId(model.modelId) ||
        typeof model.displayName !== "string" || model.displayName.length > 160 ||
        typeof model.architecture !== "string" || model.architecture.length > 64 ||
        typeof model.version !== "string" || model.version.length > 64 ||
        !Number.isSafeInteger(model.sampleRateHz) || model.sampleRateHz < 8000 || model.sampleRateHz > 192000 ||
        !Number.isSafeInteger(model.featureDims) || model.featureDims < 1 || model.featureDims > 2048 ||
        typeof model.usesF0 !== "boolean" ||
        typeof model.authorClaim !== "string" || model.authorClaim.length > 128 ||
        typeof model.licenseClaim !== "string" || model.licenseClaim.length > 128 ||
        !Number.isSafeInteger(model.sizeBytes) || model.sizeBytes < 1 ||
        typeof model.approved !== "boolean" ||
        (model.approvedAt !== null && (typeof model.approvedAt !== "string" || !Number.isFinite(Date.parse(model.approvedAt)))) ||
        (model.approved && !model.approvedAt) || (!model.approved && model.approvedAt !== null)) {
      throw new TypeError("invalid local model catalogue");
    }
    return Object.freeze({ ...model });
  });
}
function validDeviceChoice(value) {
  if (!value || typeof value !== "object") return false;
  if (value.kind === "system-default") return Object.keys(value).length === 1;
  return value.kind === "explicit" && Object.keys(value).length === 2 && isOpaque(value.deviceId, 256);
}
function validFormat(value) {
  return value && typeof value === "object" &&
    Object.keys(value).sort().join(",") === "channelCount,sampleRateHz" &&
    Number.isSafeInteger(value.sampleRateHz) && value.sampleRateHz >= 8000 && value.sampleRateHz <= 192000 &&
    Number.isSafeInteger(value.channelCount) && value.channelCount >= 1 && value.channelCount <= 2;
}
function validRequest(request, approvedIds) {
  return request && typeof request === "object" &&
    Object.keys(request).sort().join(",") === "inputDevice,inputFormat,modelId,outputDevice,outputFormat" &&
    approvedIds.has(request.modelId) &&
    validDeviceChoice(request.inputDevice) && validDeviceChoice(request.outputDevice) &&
    validFormat(request.inputFormat) && validFormat(request.outputFormat);
}
class EventStream {
  constructor(sessionId) { this.id = sessionId; this.sequence = 0; this.started = false; this.terminal = false; }
  accept(event) {
    if (!event || typeof event !== "object" || event.version !== 1 || event.sessionId !== this.id ||
        !Number.isSafeInteger(event.eventSequence) || event.eventSequence <= this.sequence ||
        this.terminal || !["started","metrics","degraded","stopped","cancelled","failed"].includes(event.type)) return false;
    if (event.type === "started") {
      if (this.started || this.sequence !== 0) return false;
      this.started = true;
    } else if (["metrics","degraded","stopped","cancelled"].includes(event.type) && !this.started) return false;
    this.sequence = event.eventSequence;
    if (["stopped","cancelled","failed"].includes(event.type)) this.terminal = true;
    return true;
  }
}

const approvedIds = new Set();
const listeners = new Set();
const streams = new Map();
const settled = new Set();
let listening = false;

function dispatch(_electronEvent, event) {
  if (!event || !isOpaque(event.sessionId) || settled.has(event.sessionId)) return;
  let stream = streams.get(event.sessionId);
  if (!stream) {
    if (event.type !== "started" && event.type !== "failed") return;
    if (streams.size >= 8) return;
    stream = new EventStream(event.sessionId);
    streams.set(event.sessionId, stream);
  }
  if (!stream.accept(event)) return;
  if (stream.terminal) {
    streams.delete(event.sessionId);
    settled.add(event.sessionId);
    if (settled.size > 64) settled.delete(settled.values().next().value);
  }
  for (const listener of [...listeners]) {
    try { listener(Object.freeze({ ...event })); } catch { /* isolate renderer listeners */ }
  }
}

const bridge = Object.freeze({
  armMicrophone: () => invoke(channels.armMicrophone),
  listInputDevices: () => invoke(channels.listInputDevices),
  listOutputDevices: () => invoke(channels.listOutputDevices),
  async listLocalModels() {
    const models = validModelRows(await invoke(channels.listLocalModels));
    approvedIds.clear();
    for (const model of models) if (model.approved) approvedIds.add(model.modelId);
    return models;
  },
  async approveLocalModel(modelId, consent) {
    if (!validModelId(modelId) || !consent || consent.licenseConfirmed !== true ||
        consent.voicePermissionConfirmed !== true ||
        Object.keys(consent).sort().join(",") !== "licenseConfirmed,voicePermissionConfirmed") {
      throw new TypeError("Both model licence and source-voice permission must be confirmed.");
    }
    const result = await invoke(channels.approveLocalModel, {
      modelId, licenseConfirmed: true, voicePermissionConfirmed: true
    });
    if (result?.modelId !== modelId || result?.approved !== true) throw new TypeError("model approval was not confirmed");
    approvedIds.add(modelId);
    return result;
  },
  async revokeLocalModel(modelId) {
    if (!validModelId(modelId)) throw new TypeError("invalid local model ID");
    const result = await invoke(channels.revokeLocalModel, { modelId });
    if (result?.modelId !== modelId || result?.approved !== false) throw new TypeError("model revocation was not confirmed");
    approvedIds.delete(modelId);
    return result;
  },
  async start(request) {
    if (!validRequest(request, approvedIds)) throw new TypeError("select a locally approved model and valid audio devices");
    return invoke(channels.start, {
      modelId: request.modelId,
      inputDevice: { ...request.inputDevice },
      outputDevice: { ...request.outputDevice },
      inputFormat: { ...request.inputFormat },
      outputFormat: { ...request.outputFormat }
    });
  },
  stop(sessionId) {
    if (!isOpaque(sessionId)) throw new TypeError("invalid conversion session ID");
    return invoke(channels.stop, { sessionId });
  },
  cancel(sessionId) {
    if (!isOpaque(sessionId)) throw new TypeError("invalid conversion session ID");
    return invoke(channels.cancel, { sessionId });
  },
  onEvent(listener) {
    if (typeof listener !== "function") throw new TypeError("listener must be a function");
    listeners.add(listener);
    if (!listening) {
      ipcRenderer.on(channels.event, dispatch);
      listening = true;
    }
    let active = true;
    return () => {
      if (!active) return;
      active = false;
      listeners.delete(listener);
      if (listeners.size === 0 && listening) {
        ipcRenderer.removeListener(channels.event, dispatch);
        listening = false;
        streams.clear();
      }
    };
  }
});

contextBridge.exposeInMainWorld("brightdeskVoiceConversion", bridge);
contextBridge.exposeInMainWorld("brightdeskVoiceManager", Object.freeze({
  openModelsFolder: () => invoke(openModelsFolderChannel),
  importLocalModel: () => invoke(importLocalModelChannel)
}));
