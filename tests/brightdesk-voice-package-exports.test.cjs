"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.resolve(__dirname, "..");
const manifest = JSON.parse(fs.readFileSync(path.join(root, "package.json"), "utf8"));

test("root package exports every shared adapter for CommonJS consumers", () => {
  const expected = [
    "@brightdesk/voice",
    "@brightdesk/voice/channels",
    "@brightdesk/voice/electron/main",
    "@brightdesk/voice/electron/preload",
    "@brightdesk/voice/electron/native-engine",
    "@brightdesk/voice/insertion"
  ];
  for (const specifier of expected) assert.doesNotThrow(() => require(specifier), specifier);
  assert.equal(typeof require("@brightdesk/voice").validateDictationEvent, "function");
  assert.equal(typeof require("@brightdesk/voice/channels").DICTATION_IPC.start, "string");
  assert.equal(typeof require("@brightdesk/voice/electron/main").registerDictationIpcHost, "function");
  assert.equal(typeof require("@brightdesk/voice/electron/preload").exposeDictationBridge, "function");
  assert.equal(typeof require("@brightdesk/voice/electron/native-engine").createNativeVoiceEngineAdapter, "function");
  assert.equal(typeof require("@brightdesk/voice/insertion").TranscriptInsertionSession, "function");
});

test("every exported adapter has an accessible TypeScript declaration", () => {
  for (const [subpath, entry] of Object.entries(manifest.exports)) {
    assert.equal(typeof entry.types, "string", subpath + " must have a types export");
    assert.equal(fs.existsSync(path.resolve(root, entry.types)), true, entry.types);
  }
});
