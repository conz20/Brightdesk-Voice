"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const { createNativeVoiceEngineAdapter } = require("../packages/bridge-contract/native-engine.cjs");

const approvedModelIds = new Set(["local-rvc-model-1"]);
const validRequest = () => ({
  modelId: "local-rvc-model-1",
  inputDevice: { kind: "system-default" },
  outputDevice: { kind: "explicit", deviceId: "speaker-1" },
  inputFormat: { sampleRateHz: 48000, channelCount: 1 },
  outputFormat: { sampleRateHz: 48000, channelCount: 2 }
});

class FakeChild extends EventEmitter {
  constructor({ rejectStart = false } = {}) {
    super();
    this.stdout = new EventEmitter();
    this.stdin = new EventEmitter();
    this.stdin.destroyed = false;
    this.requests = [];
    this.killed = false;
    this.rejectStart = rejectStart;
    this.stdin.write = (line) => {
      const request = JSON.parse(line);
      this.requests.push(request);
      const response = (payload) => this.stdout.emit("data", Buffer.from(JSON.stringify({
        protocol: 1, type: "response", requestId: request.requestId, ok: true, payload
      }) + "\n"));
      const error = (errorCode) => this.stdout.emit("data", Buffer.from(JSON.stringify({
        protocol: 1, type: "response", requestId: request.requestId, ok: false, errorCode
      }) + "\n"));
      const event = (value) => this.stdout.emit("data", Buffer.from(JSON.stringify({
        protocol: 1, type: "conversion-event", event: value
      }) + "\n"));

      if (request.method === "listInputDevices") response({
        devices: [{ deviceId: "mic-1", label: "Microphone", isSystemDefault: true }]
      });
      else if (request.method === "listOutputDevices") response({
        devices: [{ deviceId: "speaker-1", label: "Speakers", isSystemDefault: true }]
      });
      else if (request.method === "startVoiceConversion" && this.rejectStart) {
        error("model-unavailable");
      } else if (request.method === "startVoiceConversion") {
        event({ version: 1, sessionId: request.payload.sessionId, eventSequence: 1, type: "started" });
        response({ accepted: true });
      } else if (request.method === "stopVoiceConversion") {
        event({ version: 1, sessionId: request.payload.sessionId, eventSequence: 2, type: "stopped" });
        response({ stopped: true });
      } else if (request.method === "cancelVoiceConversion") {
        event({ version: 1, sessionId: request.payload.sessionId, eventSequence: 2, type: "cancelled" });
        response({ cancelled: true });
      }
      return true;
    };
    this.stdin.end = () => { this.stdin.destroyed = true; };
  }
  kill() {
    this.killed = true;
    this.emit("close", 0, null);
    return true;
  }
}

function setup(options = {}) {
  const child = new FakeChild(options);
  const engine = createNativeVoiceEngineAdapter({
    executablePath: "/resources/brightdesk-voice-host",
    environment: { PATH: "/usr/bin", ...(options.environment || {}) },
    modelDirectory: options.modelDirectory,
    dictationDirectory: options.dictationDirectory,
    startupTimeoutMs: 1000,
    requestTimeoutMs: 1000,
    approvedModelIds,
    spawnImpl: (executablePath, args, spawnOptions) => {
      assert.equal(executablePath, "/resources/brightdesk-voice-host");
      assert.deepEqual(args, ["--protocol=v1"]);
      assert.equal(spawnOptions.shell, false);
      assert.equal(spawnOptions.windowsHide, true);
      assert.equal(spawnOptions.stdio[2], "ignore");
      const expectedEnvironment = { PATH: "/usr/bin" };
      if (options.modelDirectory) expectedEnvironment.BRIGHTDESK_VOICE_MODEL_DIRECTORY = options.modelDirectory;
      if (options.dictationDirectory) {
        expectedEnvironment.BRIGHTDESK_VOICE_DICTATION_DIRECTORY = options.dictationDirectory;
      }
      assert.deepEqual(spawnOptions.env, expectedEnvironment);
      queueMicrotask(() => child.stdout.emit("data", Buffer.from(
        JSON.stringify({ protocol: 1, type: "ready", runtimeVersion: "test" }) + "\n"
      )));
      return child;
    }
  });
  return { engine, child };
}

test("shared native process lists both input and output devices through the conversion surface", async () => {
  const { engine, child } = setup();
  const inputs = await engine.voiceConversion.listInputDevices();
  const outputs = await engine.voiceConversion.listOutputDevices();
  assert.deepEqual(inputs, [{ deviceId: "mic-1", label: "Microphone", isSystemDefault: true }]);
  assert.deepEqual(outputs, [{ deviceId: "speaker-1", label: "Speakers", isSystemDefault: true }]);
  assert.deepEqual(child.requests.map(item => item.method), ["listInputDevices", "listOutputDevices"]);
  await engine.dispose();
  assert.equal(child.killed, true);
});

test("native conversion shares the dictation process and streams validated conversion lifecycle events", async () => {
  const { engine, child } = setup();
  const received = [];
  await engine.voiceConversion.start({
    sessionId: "conversion-session-1",
    request: validRequest(),
    emit: event => received.push(event)
  });
  await engine.voiceConversion.stop("conversion-session-1");
  assert.deepEqual(received.map(event => event.type), ["started", "stopped"]);
  const start = child.requests.find(item => item.method === "startVoiceConversion");
  assert.deepEqual(start.payload, { sessionId: "conversion-session-1", ...validRequest() });
  assert.equal(JSON.stringify(start.payload).includes("pcm"), false);
  assert.equal(JSON.stringify(start.payload).includes("modelPath"), false);
  assert.deepEqual(child.requests.map(item => item.method), ["startVoiceConversion", "stopVoiceConversion"]);
  await engine.dispose();
});

test("native conversion cancellation sends a terminal cancelled event", async () => {
  const { engine } = setup();
  const received = [];
  await engine.voiceConversion.start({
    sessionId: "conversion-session-2",
    request: validRequest(),
    emit: event => received.push(event)
  });
  await engine.voiceConversion.cancel("conversion-session-2");
  assert.deepEqual(received.map(event => event.type), ["started", "cancelled"]);
  await engine.dispose();
});

test("conversion rejects unapproved model IDs before starting the native process", async () => {
  const { engine, child } = setup();
  const request = validRequest();
  request.modelId = "not-approved";
  await assert.rejects(
    engine.voiceConversion.start({
      sessionId: "conversion-session-3",
      request,
      emit() {}
    }),
    error => error.code === "model-unavailable"
  );
  assert.equal(child.requests.length, 0);
  assert.equal(child.killed, false);
  await engine.dispose();
});

test("native model-unavailable response fails closed without an accepted conversion session", async () => {
  const { engine, child } = setup({ rejectStart: true });
  const received = [];
  await assert.rejects(
    engine.voiceConversion.start({
      sessionId: "conversion-session-4",
      request: validRequest(),
      emit: event => received.push(event)
    }),
    error => error.code === "model-unavailable"
  );
  assert.deepEqual(received, []);
  assert.equal(child.requests[0].method, "startVoiceConversion");
  await engine.dispose();
});

test("dictation and conversion cannot start simultaneously in one native process", async () => {
  const { engine } = setup();
  const received = [];
  // The current native prototype refuses dictation start. This fake event path
  // verifies the conversion adapter reuses the process-wide session boundary.
  await engine.voiceConversion.start({
    sessionId: "conversion-session-5",
    request: validRequest(),
    emit: event => received.push(event)
  });
  await assert.rejects(
    engine.start({
      sessionId: "dictation-session-1",
      request: { languageTag: "en-AU", device: { kind: "system-default" } },
      emit() {}
    }),
    error => error.code === "invalid-session"
  );
  await engine.voiceConversion.cancel("conversion-session-5");
  await engine.dispose();
});

test("native conversion host rejects malformed event envelopes and terminates the shared process", async () => {
  const { engine, child } = setup();
  const received = [];
  await engine.voiceConversion.start({
    sessionId: "conversion-session-6",
    request: validRequest(),
    emit: event => received.push(event)
  });
  child.stdout.emit("data", Buffer.from(JSON.stringify({
    protocol: 1,
    type: "conversion-event",
    event: {
      version: 1,
      sessionId: "conversion-session-6",
      eventSequence: 2,
      type: "metrics",
      inputFrames: 480,
      outputFrames: 480,
      processingMicros: 500,
      pcm: [1, 2, 3]
    }
  }) + "\n"));
  assert.deepEqual(received.map(event => event.type), ["started", "failed"]);
  assert.equal(received.at(-1).code, "conversion-failed");
  assert.equal(child.killed, true);
  await engine.dispose();
});


test("trusted model directory is passed explicitly to the child process environment", async () => {
  const modelDirectory = "/var/lib/brightdesk/voice-models";
  const { engine, child } = setup({
    modelDirectory,
    environment: {
      BRIGHTDESK_VOICE_MODEL_DIRECTORY: "/untrusted/from-env",
      EXTRA: "discard"
    }
  });
  await engine.voiceConversion.listInputDevices();
  assert.equal(child.requests[0].method, "listInputDevices");
  await engine.dispose();
});

test("the installed dictation folder is passed to the host, never one from the inherited environment", async () => {
  const dictationDirectory = "/opt/Brightdesk Pages/resources/native-host/dictation";
  const { engine, child } = setup({
    dictationDirectory,
    environment: { BRIGHTDESK_VOICE_DICTATION_DIRECTORY: "/untrusted/from-env" }
  });
  await engine.voiceConversion.listInputDevices();
  assert.equal(child.requests[0].method, "listInputDevices");
  await engine.dispose();
});

test("the dictation folder must be an absolute path", () => {
  for (const dictationDirectory of ["native-host/dictation", "/opt/dictation\u0000x", 42]) {
    assert.throws(() => createNativeVoiceEngineAdapter({
      executablePath: "/resources/brightdesk-voice-host",
      dictationDirectory,
      approvedModelIds
    }), TypeError);
  }
});

test("native voice model directory must be an absolute trusted main-process path", () => {
  assert.throws(() => createNativeVoiceEngineAdapter({
    executablePath: "/resources/brightdesk-voice-host",
    modelDirectory: "models/voices",
    approvedModelIds
  }), TypeError);
});
