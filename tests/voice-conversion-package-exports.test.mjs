import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import * as conversionEsm from "@brightdesk/voice/conversion";
import { VOICE_CONVERSION_IPC as channelsEsm } from "@brightdesk/voice/channels";
import { registerVoiceConversionIpcHost as hostEsm } from "@brightdesk/voice/electron/conversion-main";
import { exposeVoiceConversionBridge as preloadEsm } from "@brightdesk/voice/electron/conversion-preload";

const require = createRequire(import.meta.url);
const conversionCjs = require("@brightdesk/voice/conversion");
const channelsCjs = require("@brightdesk/voice/channels");
const hostCjs = require("@brightdesk/voice/electron/conversion-main");
const preloadCjs = require("@brightdesk/voice/electron/conversion-preload");

test("conversion contract, main host and preload export from both ESM and CommonJS", () => {
  assert.equal(typeof conversionEsm.validateVoiceConversionStartRequest, "function");
  assert.equal(typeof conversionCjs.validateVoiceConversionStartRequest, "function");
  assert.equal(typeof hostEsm.registerVoiceConversionIpcHost, "function");
  assert.equal(typeof hostCjs.registerVoiceConversionIpcHost, "function");
  assert.equal(typeof preloadEsm.exposeVoiceConversionBridge, "function");
  assert.equal(typeof preloadCjs.exposeVoiceConversionBridge, "function");
  assert.deepEqual(channelsEsm.VOICE_CONVERSION_IPC, channelsCjs.VOICE_CONVERSION_IPC);
});
