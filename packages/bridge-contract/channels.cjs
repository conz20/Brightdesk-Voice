"use strict";
module.exports = {
  DICTATION_IPC: Object.freeze({
    listInputDevices: "brightdesk:dictation:v1:list-input-devices",
    start: "brightdesk:dictation:v1:start",
    stop: "brightdesk:dictation:v1:stop",
    cancel: "brightdesk:dictation:v1:cancel",
    event: "brightdesk:dictation:v1:event"
  }),
  VOICE_CONVERSION_IPC: Object.freeze({
    getCapabilities: "brightdesk:voice-conversion:v1:get-capabilities",
    listInputDevices: "brightdesk:voice-conversion:v1:list-input-devices",
    listOutputDevices: "brightdesk:voice-conversion:v1:list-output-devices",
    armMicrophone: "brightdesk:voice-conversion:v1:arm-microphone",
    listLocalModels: "brightdesk:voice-conversion:v1:list-local-models",
    approveLocalModel: "brightdesk:voice-conversion:v1:approve-local-model",
    revokeLocalModel: "brightdesk:voice-conversion:v1:revoke-local-model",
    start: "brightdesk:voice-conversion:v1:start",
    stop: "brightdesk:voice-conversion:v1:stop",
    cancel: "brightdesk:voice-conversion:v1:cancel",
    event: "brightdesk:voice-conversion:v1:event"
  })
};
