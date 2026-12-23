"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { createNativeVoiceEngineAdapter } = require("../packages/bridge-contract/native-engine.cjs");
const { exposeVoiceConversionBridge } = require("../packages/bridge-contract/conversion-preload.cjs");
const { isMainFrameEvent } = require("../packages/bridge-contract/trusted-sender.cjs");

const HOST = path.join(__dirname, "fixtures", "scripted-native-host.cjs");
const MODEL_ID = "a".repeat(64);
const request = () => ({
  modelId: MODEL_ID,
  inputDevice: { kind: "system-default" },
  outputDevice: { kind: "system-default" },
  inputFormat: { sampleRateHz: 48000, channelCount: 1 },
  outputFormat: { sampleRateHz: 48000, channelCount: 2 }
});

function setup(t, { behaviour = "normal", ...options } = {}) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-voice-recovery-"));
  const logFile = path.join(directory, "lifecycle.log");
  const spawned = [];
  const exits = [];
  const engine = createNativeVoiceEngineAdapter({
    executablePath: process.execPath,
    environment: { ...process.env, TEMP: logFile, XDG_RUNTIME_DIR: "/run/user/1000", PRIVATE_VALUE: "no" },
    requestTimeoutMs: 1000,
    approvedModelIds: new Set([MODEL_ID]),
    spawnImpl: (executable, _args, spawnOptions) => {
      spawned.push(spawnOptions);
      const child = spawn(executable, [HOST, behaviour], spawnOptions);
      exits.push(new Promise(resolve => child.once("close", resolve)));
      return child;
    },
    ...options
  });
  t.after(async () => {
    await engine.dispose();
    // dispose() does not wait for the process, which writes to this folder as it exits.
    await Promise.all(exits);
    fs.rmSync(directory, { recursive: true, force: true });
  });
  const lifecycle = () => fs.readFileSync(logFile, "utf8").trim().split("\n").map(line => {
    const [type, pid, time] = line.split(" ");
    return { type, pid, time: Number(time) };
  });
  return { engine, spawned, lifecycle };
}

test("a crashed engine is replaced on the next request", async t => {
  const { engine, spawned } = setup(t);
  const [first] = await engine.listInputDevices();
  await assert.rejects(engine.voiceConversion.listOutputDevices(), error => error.code === "capture-failed");
  const [second] = await engine.listInputDevices();
  assert.notEqual(first.deviceId, second.deviceId);
  assert.equal(spawned.length, 2);
});

test("a crash ends the active session once and a new session can start", async t => {
  const { engine } = setup(t);
  const events = [];
  const emit = event => events.push(event);
  await engine.voiceConversion.start({ sessionId: "one", request: request(), emit });
  await assert.rejects(engine.voiceConversion.listOutputDevices());
  assert.deepEqual(events.map(event => event.type), ["started", "failed"]);
  await engine.voiceConversion.start({ sessionId: "two", request: request(), emit });
  await engine.voiceConversion.cancel("two");
  assert.deepEqual(events.slice(2).map(event => event.type), ["started", "cancelled"]);
});

test("stopping as a device disappears reports the lost device and keeps the engine running", async t => {
  const { engine, spawned } = setup(t);
  const events = [];
  await engine.voiceConversion.start({ sessionId: "one", request: request(), emit: event => events.push(event) });
  await engine.voiceConversion.stop("one");
  assert.equal(events.at(-1).code, "device-disappeared");
  await engine.listInputDevices();
  assert.equal(spawned.length, 1);
});

test("requests made together after a crash share one replacement process", async t => {
  const { engine, spawned } = setup(t);
  await assert.rejects(engine.voiceConversion.listOutputDevices());
  await Promise.all([engine.listInputDevices(), engine.listInputDevices(), engine.listInputDevices()]);
  assert.equal(spawned.length, 2);
});

test("a replacement never overlaps a process that is still closing", { skip: process.platform === "win32" }, async t => {
  // Windows ends a process immediately on kill(), so it has no slow-exit case.
  const { engine, lifecycle } = setup(t, { behaviour: "slow-exit", modelRequestTimeoutMs: 1000 });
  await assert.rejects(engine.voiceConversion.listLocalModels(), error => error.code === "shutdown-failed");
  await engine.listInputDevices();
  const [firstStart, firstExit, secondStart] = lifecycle();
  assert.deepEqual([firstStart.type, firstExit.type, secondStart.type], ["start", "exit", "start"]);
  assert.equal(firstStart.pid, firstExit.pid);
  assert.ok(secondStart.time >= firstExit.time);
});

test("listing large local models may take longer than an ordinary request", async t => {
  const { engine } = setup(t);
  assert.deepEqual(await engine.voiceConversion.listLocalModels(), []);
});

test("disposing while a model is still loading is immediate and permanent", async t => {
  const { engine } = setup(t, { behaviour: "never-starts" });
  const starting = engine.voiceConversion.start({ sessionId: "slow", request: request(), emit() {} });
  const refused = assert.rejects(starting);
  await new Promise(resolve => setTimeout(resolve, 300));
  const began = Date.now();
  await engine.dispose();
  assert.ok(Date.now() - began < 500);
  await refused;
  await assert.rejects(engine.listInputDevices(), error => error.code === "shutdown-failed");
});

test("a missing engine file fails every request without hanging", async t => {
  const { engine } = setup(t, {
    spawnImpl: (_executable, _args, options) => spawn(path.join(__dirname, "no-such-host"), [], options)
  });
  await assert.rejects(engine.listInputDevices(), error => error.code === "capture-failed");
  await assert.rejects(engine.listInputDevices(), error => error.code === "capture-failed");
});

test("the engine receives the Linux audio session path and no unrelated environment", async t => {
  const { engine, spawned } = setup(t);
  await engine.listInputDevices();
  assert.equal(spawned[0].env.XDG_RUNTIME_DIR, "/run/user/1000");
  assert.equal(Object.hasOwn(spawned[0].env, "PRIVATE_VALUE"), false);
});

test("engine capabilities are reported and unexpected fields are refused", async t => {
  const { engine } = setup(t);
  assert.deepEqual(await engine.voiceConversion.getCapabilities(), {
    adapterVersion: 1, runtimeVersion: "0.1.0", platform: "linux", architecture: "x86_64",
    dictation: false, voiceConversion: true, hardwareAcceleration: false
  });
  const bad = setup(t, { behaviour: "bad-capabilities" });
  await assert.rejects(bad.engine.voiceConversion.getCapabilities(), error => error.code === "conversion-failed");
});

test("only a live frame with no parent counts as the main frame", () => {
  // Shape measured in Electron 45.8.0: senderFrame has parent and detached, not isMainFrame.
  assert.equal(isMainFrameEvent({ senderFrame: { parent: null, detached: false } }), true);
  assert.equal(isMainFrameEvent({ senderFrame: { parent: {}, detached: false } }), false);
  assert.equal(isMainFrameEvent({ senderFrame: { parent: null, detached: true } }), false);
  assert.equal(isMainFrameEvent({ senderFrame: { isMainFrame: true } }), false);
  assert.equal(isMainFrameEvent({ senderFrame: null }), false);
});

test("the CommonJS preload recovers codes from Electron's wrapped invoke errors", async () => {
  let bridge;
  let failure = "device-busy";
  exposeVoiceConversionBridge({
    contextBridge: { exposeInMainWorld: (_name, value) => { bridge = value; } },
    ipcRenderer: {
      async invoke(channel) {
        if (channel.endsWith("list-local-models") && failure === null) return [];
        throw new Error("Error invoking remote method '" + channel + "': Error: " + failure);
      },
      on() {},
      removeListener() {}
    }
  });
  await assert.rejects(bridge.listInputDevices(), error => error.code === "device-busy");
  failure = "ENOENT: no such file, open '/home/user/private'";
  await assert.rejects(bridge.listInputDevices(), error =>
    error.code === "conversion-failed" && error.message === "conversion-failed");
  failure = null;
  assert.deepEqual(await bridge.listLocalModels(), []);
});
