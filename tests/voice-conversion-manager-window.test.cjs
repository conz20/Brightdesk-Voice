"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");

const SOURCE = fs.readFileSync(
  path.join(__dirname, "../packages/bridge-contract/conversion-manager.js"),
  "utf8"
);

const MODEL = {
  modelId: "model-1", displayName: "Test voice", approved: false, architecture: "RVC",
  version: "v2", sampleRateHz: 48000, featureDims: 768, sizeBytes: 2048
};
const MICROPHONE = { deviceId: "mic-1", label: "Desk microphone", isSystemDefault: true };
const SPEAKER = { deviceId: "out-1", label: "Desk speakers", isSystemDefault: true };

function element() {
  return {
    value: "", textContent: "", hidden: false, checked: false, disabled: false, children: [],
    append(...items) { this.children.push(...items); },
    replaceChildren(...items) { this.children = items; },
    addEventListener() {}
  };
}

function rejection(code) {
  return async () => { throw new Error(code); };
}

/** Runs the real window script against a minimal page and waits for its first refresh. */
async function openWindow(api) {
  const page = new Map();
  const document = {
    getElementById(id) {
      if (!page.has(id)) page.set(id, element());
      return page.get(id);
    },
    createElement: element
  };
  const window = {
    addEventListener() {},
    brightdeskVoiceManager: {},
    brightdeskVoiceConversion: Object.assign({
      listLocalModels: async () => [MODEL],
      listInputDevices: async () => [MICROPHONE],
      listOutputDevices: async () => [SPEAKER]
    }, api)
  };
  vm.runInNewContext(SOURCE, { window, document });
  await new Promise(resolve => setImmediate(resolve));
  return id => document.getElementById(id);
}

test("a failed microphone lookup still shows the local models and output devices", async () => {
  const $ = await openWindow({ listInputDevices: rejection("permission-denied") });
  assert.equal($("model-count").textContent, "1 model");
  assert.equal($("output-device").children.length, 2);
  assert.match($("error").textContent, /Microphone permission was not granted/u);
  assert.equal($("import-model").disabled, false);
});

test("a computer without a microphone is told so, not that a device was disconnected", async () => {
  const $ = await openWindow({ listInputDevices: async () => [] });
  assert.equal($("model-count").textContent, "1 model");
  assert.equal($("error").textContent, "No microphone is available.");
});

test("a failed model lookup still shows the audio devices", async () => {
  const $ = await openWindow({ listLocalModels: rejection("resource-limit") });
  assert.equal($("input-device").children.length, 2);
  assert.match($("error").textContent, /safe local resource limit/u);
});

test("no error is shown when models and devices are available", async () => {
  const $ = await openWindow({});
  assert.equal($("error").textContent, "");
  assert.equal($("model-message").textContent, "Local model catalogue refreshed.");
});
