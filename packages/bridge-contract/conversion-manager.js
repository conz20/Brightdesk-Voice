const api = window.brightdeskVoiceConversion;
const manager = window.brightdeskVoiceManager;

const $ = id => document.getElementById(id);
const elements = {
  modelSelect: $("model-select"),
  modelDetails: $("model-details"),
  modelCount: $("model-count"),
  consentPanel: $("consent-panel"),
  licenseConfirmed: $("license-confirmed"),
  voiceConfirmed: $("voice-confirmed"),
  approve: $("approve-model"),
  approvedPanel: $("approved-panel"),
  revoke: $("revoke-model"),
  inputDevice: $("input-device"),
  outputDevice: $("output-device"),
  start: $("start"),
  stop: $("stop"),
  cancel: $("cancel"),
  status: $("status"),
  error: $("error"),
  modelMessage: $("model-message"),
  importModel: $("import-model")
};

let models = [];
let selectedModel = null;
let activeSessionId = null;
let pendingStart = false;
let terminalSessionId = null;
let unsubscribe = null;
let working = false;

function showError(error) {
  // contextBridge keeps only the message of a thrown error, and the preload sets it to the code.
  const code = typeof error?.code === "string" ? error.code : error?.message;
  const messages = {
    "permission-denied": "Microphone permission was not granted. Check your operating system's microphone settings.",
    "no-input-device": "No microphone is available.",
    "no-output-device": "No audio output device is available.",
    "device-busy": "The selected audio device is already in use.",
    "device-disappeared": "An audio device was disconnected. Refresh the device list.",
    "unsupported-device-format": "The selected device does not support the audio format required for conversion.",
    "model-unavailable": "That local model is not available or has not been approved.",
    "model-invalid": "The local model is incomplete or invalid for voice conversion.",
    "resource-limit": "The request exceeds a safe local resource limit.",
    "session-already-active": "Another voice conversion session is already active.",
    "conversion-failed": "Voice conversion could not be started or continued.",
    "capture-failed": "The microphone could not be opened.",
    "render-failed": "The selected audio output could not be opened.",
    "shutdown-failed": "Voice conversion did not close safely. Close this window and try again."
  };
  elements.error.textContent = messages[code] || messages["conversion-failed"];
}

function clearError() {
  elements.error.textContent = "";
}

function setWorking(value) {
  working = value;
  updateControls();
}

function updateControls() {
  const approved = selectedModel?.approved === true;
  elements.start.disabled = working || Boolean(activeSessionId) || !approved;
  elements.stop.disabled = working || !activeSessionId;
  elements.cancel.disabled = working || !activeSessionId;
  elements.importModel.disabled = working || Boolean(activeSessionId) || pendingStart;
  elements.approve.disabled = working ||
    !selectedModel || selectedModel.approved ||
    !elements.licenseConfirmed.checked ||
    !elements.voiceConfirmed.checked;
}

function renderModels() {
  const previousId = elements.modelSelect.value;
  elements.modelSelect.replaceChildren();
  if (models.length === 0) {
    const option = document.createElement("option");
    option.value = "";
    option.textContent = "No compatible local voice models found";
    elements.modelSelect.append(option);
    selectedModel = null;
  } else {
    for (const model of models) {
      const option = document.createElement("option");
      option.value = model.modelId;
      option.textContent = model.displayName + (model.approved ? " — Approved" : " — Approval required");
      elements.modelSelect.append(option);
    }
    elements.modelSelect.value = models.some(model => model.modelId === previousId)
      ? previousId
      : models[0].modelId;
    selectedModel = models.find(model => model.modelId === elements.modelSelect.value) || null;
  }
  elements.modelCount.textContent = models.length + (models.length === 1 ? " model" : " models");
  renderSelectedModel();
}

function addMeta(container, label, value) {
  const item = document.createElement("div");
  item.className = "meta-item";
  const name = document.createElement("span");
  name.textContent = label;
  const detail = document.createElement("strong");
  detail.textContent = value;
  item.append(name, detail);
  container.append(item);
}

function renderSelectedModel() {
  elements.modelDetails.replaceChildren();
  elements.consentPanel.hidden = true;
  elements.approvedPanel.hidden = true;
  elements.licenseConfirmed.checked = false;
  elements.voiceConfirmed.checked = false;
  if (!selectedModel) {
    const message = document.createElement("p");
    message.className = "muted";
    message.textContent = "Place supported .vfr or .vfrm files in your local model folder, then refresh.";
    elements.modelDetails.append(message);
    updateControls();
    return;
  }
  const grid = document.createElement("div");
  grid.className = "model-meta";
  addMeta(grid, "Architecture", selectedModel.architecture + " " + selectedModel.version);
  addMeta(grid, "Sample rate", selectedModel.sampleRateHz + " Hz");
  addMeta(grid, "Feature dimensions", String(selectedModel.featureDims));
  addMeta(grid, "Author claim", selectedModel.authorClaim || "Not supplied");
  addMeta(grid, "Licence claim", selectedModel.licenseClaim || "Not supplied / unverified");
  addMeta(grid, "Model size", formatBytes(selectedModel.sizeBytes));
  elements.modelDetails.append(grid);

  if (selectedModel.approved) {
    elements.approvedPanel.hidden = false;
  } else {
    elements.consentPanel.hidden = false;
  }
  updateControls();
}

function formatBytes(value) {
  if (value >= 1024 * 1024 * 1024) return (value / (1024 * 1024 * 1024)).toFixed(1) + " GB";
  if (value >= 1024 * 1024) return (value / (1024 * 1024)).toFixed(1) + " MB";
  return Math.max(1, Math.round(value / 1024)) + " KB";
}

function fillDevices(select, devices, direction) {
  const previous = select.value;
  select.replaceChildren();
  const defaultOption = document.createElement("option");
  defaultOption.value = "default";
  defaultOption.textContent = "System default " + direction;
  select.append(defaultOption);
  for (const device of devices) {
    const option = document.createElement("option");
    option.value = device.deviceId;
    option.textContent = device.label + (device.isSystemDefault ? " (system default)" : "");
    select.append(option);
  }
  select.value = devices.some(device => device.deviceId === previous)
    ? previous
    : "default";
}

async function refresh() {
  setWorking(true);
  clearError();
  try {
    // Each list is shown on its own, so a missing microphone does not hide the user's models.
    const [foundModels, inputs, outputs] = await Promise.allSettled([
      api.listLocalModels(),
      api.listInputDevices(),
      api.listOutputDevices()
    ]);
    if (foundModels.status === "fulfilled") {
      models = foundModels.value;
      renderModels();
      elements.modelMessage.textContent = models.length
        ? "Local model catalogue refreshed."
        : "No complete compatible model files were found. No models are downloaded.";
    }
    const inputDevices = inputs.status === "fulfilled" ? inputs.value : [];
    const outputDevices = outputs.status === "fulfilled" ? outputs.value : [];
    fillDevices(elements.inputDevice, inputDevices, "microphone");
    fillDevices(elements.outputDevice, outputDevices, "output");
    const failed = [foundModels, inputs, outputs].find(result => result.status === "rejected");
    if (failed) throw failed.reason;
    if (inputDevices.length === 0) showError({ code: "no-input-device" });
    else if (outputDevices.length === 0) showError({ code: "no-output-device" });
  } catch (error) {
    showError(error);
  } finally {
    setWorking(false);
  }
}

async function importLocalModel() {
  setWorking(true);
  clearError();
  try {
    const result = await manager.importLocalModel();
    if (result?.cancelled === true) return;
    models = await api.listLocalModels();
    renderModels();
    if (result?.imported === true) {
      elements.modelMessage.textContent =
        result.displayName + " was imported locally. Review its licence and source-voice rights before approval.";
    } else if (result?.alreadyPresent === true) {
      elements.modelMessage.textContent = "That file is already inside the local model folder. The catalogue has been refreshed.";
    } else {
      elements.modelMessage.textContent = "The local model catalogue has been refreshed.";
    }
  } catch (error) {
    showError(error);
  } finally {
    setWorking(false);
  }
}

function deviceChoice(value) {
  return value === "default"
    ? { kind: "system-default" }
    : { kind: "explicit", deviceId: value };
}

function subscribeEvents() {
  if (unsubscribe) unsubscribe();
  unsubscribe = api.onEvent(event => {
    if (!activeSessionId && pendingStart &&
        (event.type === "started" || event.type === "failed")) {
      if (event.type === "started") activeSessionId = event.sessionId;
      else {
        terminalSessionId = event.sessionId;
        pendingStart = false;
        elements.status.textContent = "Conversion failed";
        showError({ code: event.code });
        updateControls();
        return;
      }
    }
    if (event.sessionId !== activeSessionId) return;
    if (event.type === "started") {
      elements.status.textContent = "Converting audio locally";
    } else if (event.type === "stopped") {
      terminalSessionId = event.sessionId;
      activeSessionId = null;
      elements.status.textContent = "Stopped";
      updateControls();
    } else if (event.type === "cancelled") {
      terminalSessionId = event.sessionId;
      activeSessionId = null;
      elements.status.textContent = "Cancelled";
      updateControls();
    } else if (event.type === "failed") {
      terminalSessionId = event.sessionId;
      activeSessionId = null;
      elements.status.textContent = "Conversion failed";
      showError({ code: event.code });
      updateControls();
    }
  });
}

async function approveSelectedModel() {
  if (!selectedModel || !elements.licenseConfirmed.checked || !elements.voiceConfirmed.checked) return;
  setWorking(true);
  clearError();
  try {
    await api.approveLocalModel(selectedModel.modelId, {
      licenseConfirmed: true,
      voicePermissionConfirmed: true
    });
    models = await api.listLocalModels();
    renderModels();
    elements.modelMessage.textContent = "Model approval saved on this device.";
  } catch (error) {
    showError(error);
  } finally {
    setWorking(false);
  }
}

async function revokeSelectedModel() {
  if (!selectedModel?.approved) return;
  setWorking(true);
  clearError();
  try {
    await api.revokeLocalModel(selectedModel.modelId);
    models = await api.listLocalModels();
    renderModels();
    elements.modelMessage.textContent = "Model approval revoked.";
  } catch (error) {
    showError(error);
  } finally {
    setWorking(false);
  }
}

async function startConversion() {
  if (!selectedModel?.approved || activeSessionId || pendingStart) return;
  setWorking(true);
  clearError();
  try {
    await api.armMicrophone();
    subscribeEvents();
    pendingStart = true;
    terminalSessionId = null;
    const result = await api.start({
      modelId: selectedModel.modelId,
      inputDevice: deviceChoice(elements.inputDevice.value),
      outputDevice: deviceChoice(elements.outputDevice.value),
      inputFormat: { sampleRateHz: 48000, channelCount: 1 },
      outputFormat: { sampleRateHz: 48000, channelCount: 2 }
    });
    // The "started" event usually arrives first and has already set the running status.
    if (!activeSessionId && terminalSessionId !== result.sessionId) {
      activeSessionId = result.sessionId;
      elements.status.textContent = "Starting local conversion";
    }
    pendingStart = false;
  } catch (error) {
    pendingStart = false;
    activeSessionId = null;
    showError(error);
    elements.status.textContent = "Not running";
  } finally {
    setWorking(false);
  }
}

async function stopConversion(cancel) {
  if (!activeSessionId) return;
  setWorking(true);
  clearError();
  const sessionId = activeSessionId;
  try {
    if (cancel) await api.cancel(sessionId);
    else await api.stop(sessionId);
  } catch (error) {
    showError(error);
    activeSessionId = null;
  } finally {
    setWorking(false);
    updateControls();
  }
}

$("refresh").addEventListener("click", refresh);
elements.importModel.addEventListener("click", importLocalModel);
$("open-model-folder").addEventListener("click", async () => {
  clearError();
  try { await manager.openModelsFolder(); }
  catch (error) { showError(error); }
});
elements.modelSelect.addEventListener("change", () => {
  selectedModel = models.find(model => model.modelId === elements.modelSelect.value) || null;
  renderSelectedModel();
});
elements.licenseConfirmed.addEventListener("change", updateControls);
elements.voiceConfirmed.addEventListener("change", updateControls);
elements.approve.addEventListener("click", approveSelectedModel);
elements.revoke.addEventListener("click", revokeSelectedModel);
elements.start.addEventListener("click", startConversion);
elements.stop.addEventListener("click", () => stopConversion(false));
elements.cancel.addEventListener("click", () => stopConversion(true));

window.addEventListener("beforeunload", () => {
  if (unsubscribe) unsubscribe();
  if (activeSessionId) void api.cancel(activeSessionId).catch(() => {});
});

refresh();
