"use strict";

// Runs the shipped adapter against the compiled native host. CI sets the path after
// building it. No model and no audio hardware are used, so this proves the process
// boundary, not audio quality or a working microphone.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { createNativeVoiceEngineAdapter } = require("../packages/bridge-contract/native-engine.cjs");

const executablePath = process.env.BRIGHTDESK_VOICE_NATIVE_HOST;
const skip = executablePath ? false : "BRIGHTDESK_VOICE_NATIVE_HOST is not set";
const RUST_PLATFORMS = { darwin: "macos", linux: "linux", win32: "windows" };
const MODEL_ID = "a".repeat(64);

function setup(t) {
  const modelDirectory = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-voice-models-")));
  const children = [];
  const engine = createNativeVoiceEngineAdapter({
    executablePath,
    modelDirectory,
    approvedModelIds: new Set([MODEL_ID]),
    spawnImpl: (...args) => {
      const child = spawn(...args);
      children.push(child);
      return child;
    }
  });
  t.after(async () => {
    await engine.dispose();
    fs.rmSync(modelDirectory, { recursive: true, force: true });
  });
  return { engine, children, modelDirectory };
}

test("the compiled engine reports conversion support for this platform", { skip }, async t => {
  const { engine } = setup(t);
  const capabilities = await engine.voiceConversion.getCapabilities();
  assert.equal(capabilities.platform, RUST_PLATFORMS[process.platform]);
  assert.equal(capabilities.voiceConversion, true);
  assert.equal(capabilities.dictation, false);
});

test("the compiled engine lists no models in an empty folder and ignores an invalid file", { skip }, async t => {
  const { engine, modelDirectory } = setup(t);
  assert.deepEqual(await engine.voiceConversion.listLocalModels(), []);
  fs.writeFileSync(path.join(modelDirectory, "broken.vfrm"), "not a voice model");
  assert.deepEqual(await engine.voiceConversion.listLocalModels(), []);
});

test("starting an approved but missing model fails with its own code and leaves the engine usable", { skip }, async t => {
  const { engine, children } = setup(t);
  const events = [];
  await assert.rejects(engine.voiceConversion.start({
    sessionId: "integration-1",
    request: {
      modelId: MODEL_ID,
      inputDevice: { kind: "system-default" },
      outputDevice: { kind: "system-default" },
      inputFormat: { sampleRateHz: 48000, channelCount: 1 },
      outputFormat: { sampleRateHz: 48000, channelCount: 2 }
    },
    emit: event => events.push(event)
  }), error => error.code === "model-unavailable");
  assert.deepEqual(events, []);
  assert.equal((await engine.voiceConversion.getCapabilities()).adapterVersion, 1);
  assert.equal(children.length, 1);
});

test("killing the compiled engine is recovered on the next request", { skip }, async t => {
  const { engine, children } = setup(t);
  await engine.voiceConversion.getCapabilities();
  const closed = new Promise(resolve => children[0].once("close", resolve));
  children[0].kill("SIGKILL");
  await closed;
  assert.equal((await engine.voiceConversion.getCapabilities()).adapterVersion, 1);
  assert.equal(children.length, 2);
});

test("disposing ends the compiled engine process", { skip }, async t => {
  const { engine, children } = setup(t);
  await engine.voiceConversion.getCapabilities();
  const closed = new Promise(resolve => children[0].once("close", resolve));
  await engine.dispose();
  await closed;
});
