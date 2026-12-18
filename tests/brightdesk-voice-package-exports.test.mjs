import test from "node:test";
import assert from "node:assert/strict";
import { validateDictationEvent } from "@brightdesk/voice";
import { DICTATION_IPC } from "@brightdesk/voice/channels";
import { registerDictationIpcHost } from "@brightdesk/voice/electron/main";
import { exposeDictationBridge } from "@brightdesk/voice/electron/preload";
import { createNativeVoiceEngineAdapter } from "@brightdesk/voice/electron/native-engine";
import { TranscriptInsertionSession } from "@brightdesk/voice/insertion";

test("root package exposes the supported ESM adapter surface", () => {
  assert.equal(typeof validateDictationEvent, "function");
  assert.equal(typeof DICTATION_IPC.start, "string");
  assert.equal(typeof registerDictationIpcHost, "function");
  assert.equal(typeof exposeDictationBridge, "function");
  assert.equal(typeof createNativeVoiceEngineAdapter, "function");
  assert.equal(typeof TranscriptInsertionSession, "function");
});
