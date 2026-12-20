"use strict";

const KEYS = [
  "adapterVersion", "architecture", "dictation", "hardwareAcceleration",
  "platform", "runtimeVersion", "voiceConversion"
];

/** Validates the engine's content-free description of what this build can do. */
function validateVoiceCapabilities(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value) ||
      Object.keys(value).sort().join(",") !== KEYS.join(",")) {
    return ["capabilities must contain exactly the documented fields"];
  }
  const errors = [];
  if (value.adapterVersion !== 1) errors.push("adapterVersion must be 1");
  for (const key of ["architecture", "platform", "runtimeVersion"]) {
    if (typeof value[key] !== "string" || !/^[A-Za-z0-9._+-]{1,64}$/u.test(value[key])) {
      errors.push(key + " must be a short identifier");
    }
  }
  for (const key of ["dictation", "hardwareAcceleration", "voiceConversion"]) {
    if (typeof value[key] !== "boolean") errors.push(key + " must be a boolean");
  }
  return errors;
}

module.exports = { validateVoiceCapabilities };
