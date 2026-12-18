"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const { createNativeVoiceEngineAdapter } = require("../packages/bridge-contract/native-engine.cjs");

class FakeChild extends EventEmitter {
  constructor() {
    super();
    this.stdout = new EventEmitter();
    this.stdin = new EventEmitter();
    this.stdin.destroyed = false;
    this.requests = [];
    this.killed = false;
    this.stdin.write = (line) => {
      const request = JSON.parse(line);
      this.requests.push(request);
      const response = (payload) => this.stdout.emit("data", Buffer.from(JSON.stringify({
        protocol: 1, type: "response", requestId: request.requestId, ok: true, payload
      }) + "\n"));
      const event = (value) => this.stdout.emit("data", Buffer.from(JSON.stringify({
        protocol: 1, type: "event", event: value
      }) + "\n"));
      if (request.method === "listInputDevices") response({
        devices: [{ deviceId: "default", label: "Default", isSystemDefault: true }]
      });
      else if (request.method === "start") {
        event({ version: 1, sessionId: request.payload.sessionId, eventSequence: 1,
          type: "started", recognitionMode: "utterance" });
        response({ accepted: true });
      } else if (request.method === "stop") {
        event({ version: 1, sessionId: request.payload.sessionId, eventSequence: 2,
          type: "stopped" });
        response({ stopped: true });
      } else if (request.method === "cancel") {
        event({ version: 1, sessionId: request.payload.sessionId, eventSequence: 2,
          type: "cancelled" });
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

function setup() {
  const child = new FakeChild();
  const engine = createNativeVoiceEngineAdapter({
    executablePath: "/resources/brightdesk-voice-host",
    environment: { PATH: "/usr/bin" },
    startupTimeoutMs: 1000,
    requestTimeoutMs: 1000,
    spawnImpl: (executablePath, args, options) => {
      assert.equal(executablePath, "/resources/brightdesk-voice-host");
      assert.deepEqual(args, ["--protocol=v1"]);
      assert.equal(options.shell, false);
      assert.equal(options.windowsHide, true);
      assert.equal(options.stdio[2], "ignore");
      queueMicrotask(() => child.stdout.emit("data", Buffer.from(
        JSON.stringify({ protocol: 1, type: "ready", runtimeVersion: "test" }) + "\n"
      )));
      return child;
    }
  });
  return { engine, child };
}

test("native adapter starts one local executable with shell disabled and lists sanitized input devices", async () => {
  const { engine, child } = setup();
  const devices = await engine.listInputDevices();
  assert.deepEqual(devices, [{ deviceId: "default", label: "Default", isSystemDefault: true }]);
  assert.equal(child.requests[0].method, "listInputDevices");
  assert.deepEqual(child.requests[0].payload, {});
  await engine.dispose();
  assert.equal(child.killed, true);
});

test("native adapter streams only validated V1 text/state events and stops terminally", async () => {
  const { engine, child } = setup();
  const received = [];
  await engine.start({
    sessionId: "local-session-1",
    request: { languageTag: "en-AU", device: { kind: "system-default" } },
    emit: event => received.push(event)
  });
  await engine.stop("local-session-1");
  assert.deepEqual(received.map(event => event.type), ["started", "stopped"]);
  assert.deepEqual(child.requests.map(request => request.method), ["start", "stop"]);
  assert.equal(child.requests.some(request => JSON.stringify(request).includes("pcm")), false);
  await engine.dispose();
});

test("native adapter cancellation emits a terminal cancelled event", async () => {
  const { engine } = setup();
  const received = [];
  await engine.start({
    sessionId: "local-session-2",
    request: { languageTag: "en-AU", device: { kind: "system-default" } },
    emit: event => received.push(event)
  });
  await engine.cancel("local-session-2");
  assert.deepEqual(received.map(event => event.type), ["started", "cancelled"]);
  await engine.dispose();
});


test("native adapter fails closed when a control request times out", async () => {
  const { engine, child } = setup();
  child.stdin.write = () => true;

  await assert.rejects(
    engine.listInputDevices(),
    (error) => error.code === "shutdown-failed"
  );
  assert.equal(child.killed, true);
  await engine.dispose();
});

test("native adapter rejects transcript events before Started and emits a safe failure", async () => {
  const { engine, child } = setup();
  child.stdin.write = (line) => {
    const request = JSON.parse(line);
    if (request.method === "start") {
      child.stdout.emit("data", Buffer.from(JSON.stringify({
        protocol: 1,
        type: "event",
        event: {
          version: 1,
          sessionId: request.payload.sessionId,
          eventSequence: 1,
          type: "partial",
          segmentId: "segment-1",
          revision: 1,
          text: "must not be accepted"
        }
      }) + "\n"));
      child.stdout.emit("data", Buffer.from(JSON.stringify({
        protocol: 1,
        type: "response",
        requestId: request.requestId,
        ok: true,
        payload: { accepted: true }
      }) + "\\n"));
    }
    return true;
  };

  const received = [];
  await assert.rejects(
    engine.start({
      sessionId: "local-session-invalid",
      request: { languageTag: "en-AU", device: { kind: "system-default" } },
      emit: (event) => received.push(event)
    }),
    (error) => error.code === "recognition-failed"
  );
  assert.deepEqual(received.map((event) => event.type), ["failed"]);
  assert.equal(child.killed, true);
});


test("native adapter registers fail-closed handlers for child pipe errors", async () => {
  const { engine, child } = setup();
  await engine.listInputDevices();
  assert.ok(child.stdin.listenerCount("error") > 0);
  assert.ok(child.stdout.listenerCount("error") > 0);
  await engine.dispose();
});


test("native adapter terminates the native child after a protocol fatal message", async () => {
  const { engine, child } = setup();
  await engine.listInputDevices();
  child.stdout.emit("data", Buffer.from(JSON.stringify({
    protocol: 1,
    type: "fatal",
    code: "model-invalid"
  }) + "\n"));
  await assert.rejects(engine.listInputDevices(), error => error.code === "shutdown-failed");
  assert.equal(child.killed, true);
  await engine.dispose();
});
