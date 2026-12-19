import test from "node:test";
import assert from "node:assert/strict";
import {
  validateVoiceConversionStartRequest,
  validateVoiceConversionEvent,
  VoiceConversionEventStream
} from "../packages/bridge-contract/conversion.mjs";

const approvedModelIds = new Set(["local-rvc-model-1"]);

const validRequest = () => ({
  modelId: "local-rvc-model-1",
  inputDevice: { kind: "system-default" },
  outputDevice: { kind: "explicit", deviceId: "speaker-1" },
  inputFormat: { sampleRateHz: 48000, channelCount: 1 },
  outputFormat: { sampleRateHz: 48000, channelCount: 2 }
});

const event = (overrides = {}) => ({
  version: 1,
  sessionId: "conversion-session-1",
  eventSequence: 1,
  type: "started",
  ...overrides
});

test("accepts an explicitly approved local model and valid input/output audio formats", () => {
  assert.deepEqual(
    validateVoiceConversionStartRequest(validRequest(), { approvedModelIds }),
    []
  );
});

test("rejects a model that is not in the trusted local model catalogue", () => {
  const request = validRequest();
  request.modelId = "unapproved-model";
  assert.ok(
    validateVoiceConversionStartRequest(request, { approvedModelIds })
      .includes("modelId is not locally approved")
  );
});

test("rejects local filesystem paths in place of opaque model identifiers", () => {
  const request = validRequest();
  request.modelId = "../models/voice.pth";
  assert.ok(validateVoiceConversionStartRequest(request, { approvedModelIds }).length > 0);
});

test("rejects malformed device selectors and audio formats", () => {
  const request = validRequest();
  request.inputDevice = { kind: "explicit", deviceId: "" };
  request.outputFormat = { sampleRateHz: 0, channelCount: 2 };
  assert.ok(validateVoiceConversionStartRequest(request, { approvedModelIds }).length >= 2);
});

test("rejects unexpected renderer-supplied fields instead of forwarding them", () => {
  const request = { ...validRequest(), modelPath: "/private/model.pth", pcm: [0, 1, 0] };
  assert.ok(validateVoiceConversionStartRequest(request, { approvedModelIds }).length > 0);
});

test("validates conversion events without allowing audio, paths or voice samples into IPC", () => {
  assert.deepEqual(validateVoiceConversionEvent(event()), []);
  assert.ok(validateVoiceConversionEvent(event({ pcm: [0, 0, 0] })).length > 0);
  assert.ok(validateVoiceConversionEvent(event({ modelPath: "/private/model.pth" })).length > 0);
  assert.ok(validateVoiceConversionEvent(event({ voiceSample: "base64-audio" })).length > 0);
});

test("requires a started event before metrics or degraded notifications", () => {
  const stream = new VoiceConversionEventStream("conversion-session-1");
  assert.equal(
    stream.accept(event({ type: "metrics", eventSequence: 1, inputFrames: 480, outputFrames: 480,
      processingMicros: 1000 })).accepted,
    false
  );
  assert.equal(stream.accept(event()).accepted, true);
  assert.equal(stream.accept(event({ type: "metrics", eventSequence: 2, inputFrames: 480,
    outputFrames: 480, processingMicros: 1000 })).accepted, true);
  assert.equal(stream.accept(event({ type: "degraded", eventSequence: 3, code: "audio-xrun" })).accepted, true);
});

test("rejects repeated or out-of-order event sequences", () => {
  const stream = new VoiceConversionEventStream("conversion-session-1");
  assert.equal(stream.accept(event()).accepted, true);
  assert.equal(stream.accept(event({ eventSequence: 1, type: "metrics", inputFrames: 10,
    outputFrames: 10, processingMicros: 10 })).accepted, false);
});

test("a terminal conversion event closes the stream permanently", () => {
  const stream = new VoiceConversionEventStream("conversion-session-1");
  assert.equal(stream.accept(event()).accepted, true);
  assert.equal(stream.accept(event({ eventSequence: 2, type: "stopped" })).accepted, true);
  assert.equal(stream.isTerminal, true);
  assert.equal(stream.accept(event({ eventSequence: 3, type: "metrics", inputFrames: 1,
    outputFrames: 1, processingMicros: 1 })).accepted, false);
});

test("rejects non-finite or unreasonable conversion metrics", () => {
  assert.ok(validateVoiceConversionEvent(event({ type: "metrics", eventSequence: 2,
    inputFrames: 480, outputFrames: 480, processingMicros: Number.POSITIVE_INFINITY })).length > 0);
  assert.ok(validateVoiceConversionEvent(event({ type: "metrics", eventSequence: 2,
    inputFrames: -1, outputFrames: 480, processingMicros: 100 })).length > 0);
});

test("does not allow a provider to emit events for another session", () => {
  const stream = new VoiceConversionEventStream("conversion-session-1");
  assert.equal(stream.accept(event({ sessionId: "different-session" })).accepted, false);
});
