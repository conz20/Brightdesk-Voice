import test from "node:test";
import assert from "node:assert/strict";
import {
  DictationEventStream,
  MAX_TRANSCRIPT_SEGMENTS,
  validateDictationEvent,
  validateDictationStartRequest
} from "../packages/bridge-contract/index.mjs";

const startRequest = {
  languageTag: "en-AU",
  device: { kind: "system-default" }
};
const event = (type, eventSequence, fields = {}) => ({
  version: 1, sessionId: "session-01", eventSequence, type, ...fields
});

test("accepts a system-default start request with an approved language", () => {
  assert.deepEqual(validateDictationStartRequest(startRequest, {
    approvedLanguageTags: new Set(["en-AU"])
  }), []);
});

test("rejects unknown request fields and unapproved language tags", () => {
  assert.ok(validateDictationStartRequest({ ...startRequest, documentText: "private" }).length > 0);
  assert.ok(validateDictationStartRequest(startRequest, {
    approvedLanguageTags: new Set(["en-US"])
  }).length > 0);
});

test("rejects explicit device choices without a valid opaque identifier", () => {
  assert.ok(validateDictationStartRequest({
    languageTag: "en-AU",
    device: { kind: "explicit", deviceId: "mic\nsecret" }
  }).length > 0);
});

test("accepts valid V1 lifecycle and transcript events", () => {
  assert.deepEqual(validateDictationEvent(event("started", 1, { recognitionMode: "utterance" })), []);
  assert.deepEqual(validateDictationEvent(event("partial", 2, {
    segmentId: "segment-1", revision: 1, text: "hello", languageTag: "en-AU", startMs: 0, endMs: 400
  })), []);
  assert.deepEqual(validateDictationEvent(event("final", 3, {
    segmentId: "segment-1", revision: 2, text: "hello."
  })), []);
});

test("rejects raw audio, unknown fields, malformed times and unsupported event types", () => {
  assert.ok(validateDictationEvent(event("started", 1, {
    recognitionMode: "utterance", pcm: [0, 1, 2]
  })).length > 0);
  assert.ok(validateDictationEvent(event("partial", 1, {
    segmentId: "s", revision: 1, text: "x", startMs: 10, endMs: 2
  })).length > 0);
  assert.ok(validateDictationEvent(event("audio", 1, { samples: [] })).length > 0);
});

test("enforces start, ordered sequence, increasing revisions and one terminal event", () => {
  const stream = new DictationEventStream("session-01");
  assert.equal(stream.accept(event("partial", 1, { segmentId: "s", revision: 1, text: "hello" })).accepted, false);
  assert.equal(stream.accept(event("started", 1, { recognitionMode: "streaming" })).accepted, true);
  assert.equal(stream.accept(event("partial", 2, { segmentId: "s", revision: 1, text: "hello" })).accepted, true);
  assert.equal(stream.accept(event("partial", 3, { segmentId: "s", revision: 1, text: "hello!" })).accepted, false);
  assert.equal(stream.accept(event("final", 3, { segmentId: "s", revision: 2, text: "hello!" })).accepted, true);
  assert.equal(stream.accept(event("stopped", 4)).accepted, true);
  assert.equal(stream.isTerminal, true);
  assert.equal(stream.accept(event("failed", 5, { code: "capture-failed" })).accepted, false);
});

test("rejects another session and refuses revisions after a final segment", () => {
  const stream = new DictationEventStream("session-01");
  stream.accept(event("started", 1, { recognitionMode: "utterance" }));
  assert.equal(stream.accept({ ...event("final", 2, { segmentId: "s", revision: 1, text: "ok" }), sessionId: "other" }).accepted, false);
  assert.equal(stream.accept(event("final", 2, { segmentId: "s", revision: 1, text: "ok" })).accepted, true);
  assert.equal(stream.accept(event("partial", 3, { segmentId: "s", revision: 2, text: "changed" })).accepted, false);
});

test("requires a started event before stop but permits cancellation during startup", () => {
  const stream = new DictationEventStream("session-01");
  assert.equal(stream.accept(event("stopped", 1)).accepted, false);
  assert.equal(stream.accept(event("cancelled", 1)).accepted, true);
});

test("requires strictly increasing event sequence numbers while allowing transport gaps", () => {
  const stream = new DictationEventStream("session-01");
  assert.equal(stream.accept(event("started", 1, { recognitionMode: "utterance" })).accepted, true);
  assert.equal(stream.accept(event("stopped", 3)).accepted, true);
  assert.equal(stream.lastSequence, 3);
});


test("bounds transcript segment tracking for a long-lived stream", () => {
  const stream = new DictationEventStream("bounded-session");
  assert.equal(stream.accept(event("started", 1, { recognitionMode: "streaming" })).accepted, true);
  for (let index = 0; index < MAX_TRANSCRIPT_SEGMENTS; index += 1) {
    const accepted = stream.accept(event("partial", index + 2, {
      segmentId: `segment-${index}`,
      revision: 1,
      text: "x"
    }));
    assert.equal(accepted.accepted, true, `segment ${index} should fit within the limit`);
  }
  const rejected = stream.accept(event("partial", MAX_TRANSCRIPT_SEGMENTS + 2, {
    segmentId: "one-too-many",
    revision: 1,
    text: "x"
  }));
  assert.equal(rejected.accepted, false);
  assert.ok(rejected.errors.some(error => error.includes("segment limit")));
  assert.equal(stream.lastSequence, MAX_TRANSCRIPT_SEGMENTS + 1);
});
