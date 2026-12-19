"use strict";

const { contextBridge, ipcRenderer } = require("electron");
const { exposeVoiceConversionBridge } = require("./conversion-preload.cjs");
const { OPEN_MODELS_FOLDER_CHANNEL } = require("./voice-manager-channels.cjs");

exposeVoiceConversionBridge({ contextBridge, ipcRenderer });

contextBridge.exposeInMainWorld("brightdeskVoiceManager", Object.freeze({
  openModelsFolder() {
    return ipcRenderer.invoke(OPEN_MODELS_FOLDER_CHANNEL);
  }
}));
