import test from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const {
  registerVoiceConversionIpcHost: registerVoiceConversionIpcHostCjs
} = require("../packages/bridge-contract/conversion-host.cjs");
import {
  registerVoiceConversionIpcHost,
  VOICE_CONVERSION_IPC
} from "../packages/bridge-contract/conversion-host.mjs";
import {
  exposeVoiceConversionBridge
} from "../packages/bridge-contract/conversion-preload.mjs";

const approvedModelIds = new Set(["local-rvc-model-1"]);

test.afterEach(() => {
  approvedModelIds.clear();
  approvedModelIds.add("local-rvc-model-1");
});
const request = () => ({
  modelId: "local-rvc-model-1",
  inputDevice: { kind: "system-default" },
  outputDevice: { kind: "explicit", deviceId: "speaker-1" },
  inputFormat: { sampleRateHz: 48000, channelCount: 1 },
  outputFormat: { sampleRateHz: 48000, channelCount: 2 }
});

class FakeIpcMain {
  handlers = new Map();
  handle(channel, handler) {
    assert.equal(this.handlers.has(channel), false);
    this.handlers.set(channel, handler);
  }
  removeHandler(channel) {
    this.handlers.delete(channel);
  }
}

function makeSender(id) {
  return {
    id,
    events: [],
    isDestroyed: () => false,
    send(channel, event) { this.events.push({ channel, event }); }
  };
}

function makeHost(overrides = {}, options = {}) {
  const ipcMain = new FakeIpcMain();
  const owner = makeSender(11);
  const other = makeSender(12);
  const calls = [];
  const engine = {
    async getCapabilities() {
      return {
        adapterVersion: 1, runtimeVersion: "test", platform: "linux", architecture: "x86_64",
        dictation: false, voiceConversion: true, hardwareAcceleration: false
      };
    },
    async listInputDevices() {
      return [{ deviceId: "mic-1", label: "Microphone", isSystemDefault: true }];
    },
    async listOutputDevices() {
      return [{ deviceId: "speaker-1", label: "Speakers", isSystemDefault: true }];
    },
    async listOutputDevices() {
      return [{ deviceId: "speaker-1", label: "Speakers", isSystemDefault: true }];
    },
    async listLocalModels() {
      return [{
  modelId: "a".repeat(64),
  displayName: "Local RVC voice",
  architecture: "v2",
  version: "2",
  sampleRateHz: 40000,
  featureDims: 768,
  usesF0: true,
  authorClaim: "",
  licenseClaim: "MIT (unverified)",
  sizeBytes: 1024
}];
    },
    async start({ sessionId, request: value, emit }) {
      calls.push({ method: "start", sessionId, request: value });
      emit({ version: 1, sessionId, eventSequence: 1, type: "started" });
      calls.push({ emit });
    },
    async stop(sessionId) {
      calls.push({ method: "stop", sessionId });
      const entry = calls.findLast(item => item.method === "start" && item.sessionId === sessionId);
      entry && calls.findLast(item => item.emit)?.emit({
        version: 1, sessionId, eventSequence: 2, type: "stopped"
      });
    },
    async cancel(sessionId) {
      calls.push({ method: "cancel", sessionId });
      const entry = calls.findLast(item => item.method === "start" && item.sessionId === sessionId);
      const startIndex = calls.findIndex(item => item.method === "start" && item.sessionId === sessionId);
      const emit = calls.slice(startIndex).findLast(item => item.emit)?.emit;
      emit?.({ version: 1, sessionId, eventSequence: 2, type: "cancelled" });
    },
    async dispose() { calls.push({ method: "dispose" }); },
    ...overrides
  };
  const host = registerVoiceConversionIpcHost({
    ipcMain,
    engine,
    isTrustedSender: event => event.sender === owner &&
      event.senderFrame?.parent === null &&
      event.senderFrame?.url === "app://brightdesk/pages.html",
    approvedModelIds,
    modelLibrary: options.modelLibrary ?? null,
    armMicrophone: options.armMicrophone ?? (async () => true),
    createSessionId: () => "conversion-session-1"
  });
  const ownerEvent = { sender: owner, senderFrame: { parent: null, url: "app://brightdesk/pages.html" } };
  const otherEvent = { sender: other, senderFrame: { parent: null, url: "app://brightdesk/pages.html" } };
  return { ipcMain, owner, other, calls, engine, host, ownerEvent, otherEvent };
}

test("microphone permission is requested only through the trusted main-process arm action", async () => {
  let permissionCalls = 0;
  const { ipcMain, ownerEvent, otherEvent, host } = makeHost({}, {
    armMicrophone: async () => {
      permissionCalls += 1;
      return true;
    }
  });
  const arm = ipcMain.handlers.get(VOICE_CONVERSION_IPC.armMicrophone);
  assert.deepEqual(await arm(ownerEvent), { granted: true });
  await assert.rejects(
    arm(otherEvent),
    error => error.code === "invalid-session"
  );
  assert.equal(permissionCalls, 1);
  await host.dispose();
});

test("denied microphone permission fails closed", async () => {
  const { ipcMain, ownerEvent, host } = makeHost({}, {
    armMicrophone: async () => false
  });
  await assert.rejects(
    ipcMain.handlers.get(VOICE_CONVERSION_IPC.armMicrophone)(ownerEvent),
    error => error.code === "permission-denied"
  );
  await host.dispose();
});

test("trusted host registers separate conversion channels and sanitizes device catalogues", async () => {
  const { ipcMain, ownerEvent, host } = makeHost();
  assert.equal(ipcMain.handlers.has(VOICE_CONVERSION_IPC.start), true);
  assert.equal(ipcMain.handlers.has(VOICE_CONVERSION_IPC.listInputDevices), true);
  assert.equal(ipcMain.handlers.has(VOICE_CONVERSION_IPC.listOutputDevices), true);
  assert.deepEqual(await ipcMain.handlers.get(VOICE_CONVERSION_IPC.listInputDevices)(ownerEvent), [
    { deviceId: "mic-1", label: "Microphone", isSystemDefault: true }
  ]);
  assert.deepEqual(await ipcMain.handlers.get(VOICE_CONVERSION_IPC.listOutputDevices)(ownerEvent), [
    { deviceId: "speaker-1", label: "Speakers", isSystemDefault: true }
  ]);
  await host.dispose();
});

test("trusted host returns only bounded local model metadata without filesystem paths", async () => {
  const { ipcMain, ownerEvent, host, calls } = makeHost();
  const models = await ipcMain.handlers.get(VOICE_CONVERSION_IPC.listLocalModels)(ownerEvent);
  assert.equal(models.length, 1);
  assert.equal(models[0].modelId, "a".repeat(64));
  assert.equal(models[0].licenseClaim, "MIT (unverified)");
  assert.equal(JSON.stringify(models).includes("path"), false);
  assert.equal(JSON.stringify(models).includes("/"), false);
  await host.dispose();
});

test("main host persists explicit model licence and voice-permission approvals and supports revocation", async () => {
  const modelId = "a".repeat(64);
  let approved = false;
  const modelLibrary = {
    approvedModelIds,
    async list() {
      return [{
        modelId,
        displayName: "Local RVC voice",
        architecture: "v2",
        version: "2",
        sampleRateHz: 40000,
        featureDims: 768,
        usesF0: true,
        authorClaim: "",
        licenseClaim: "MIT (unverified)",
        sizeBytes: 1024,
        approved,
        approvedAt: approved ? "2026-12-19T00:00:00.000Z" : null
      }];
    },
    async approve(command) {
      assert.deepEqual(command, {
        modelId,
        licenseConfirmed: true,
        voicePermissionConfirmed: true
      });
      approved = true;
      approvedModelIds.add(modelId);
      return { modelId, approved: true };
    },
    async revoke(value) {
      assert.equal(value, modelId);
      approved = false;
      approvedModelIds.delete(modelId);
      return { modelId, approved: false };
    }
  };
  const { ipcMain, ownerEvent, host } = makeHost({}, { modelLibrary });
  const list = ipcMain.handlers.get(VOICE_CONVERSION_IPC.listLocalModels);
  const approve = ipcMain.handlers.get(VOICE_CONVERSION_IPC.approveLocalModel);
  const revoke = ipcMain.handlers.get(VOICE_CONVERSION_IPC.revokeLocalModel);

  assert.equal((await list(ownerEvent))[0].approved, false);
  assert.deepEqual(await approve(ownerEvent, {
    modelId,
    licenseConfirmed: true,
    voicePermissionConfirmed: true
  }), { modelId, approved: true });
  assert.equal((await list(ownerEvent))[0].approved, true);
  assert.deepEqual(await revoke(ownerEvent, { modelId }), { modelId, approved: false });
  assert.equal((await list(ownerEvent))[0].approved, false);
  await host.dispose();
});

test("revoking an active model cancels its conversion session before removing approval", async () => {
  const modelId = "local-rvc-model-1";
  const modelLibrary = {
    approvedModelIds,
    async list() { return []; },
    async approve() { throw new Error("not-used"); },
    async revoke(value) {
      assert.equal(value, modelId);
      approvedModelIds.delete(modelId);
      return { modelId, approved: false };
    }
  };
  approvedModelIds.add(modelId);
  const { ipcMain, ownerEvent, calls, owner, host } = makeHost({}, { modelLibrary });
  await ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(ownerEvent, request());

  const result = await ipcMain.handlers.get(VOICE_CONVERSION_IPC.revokeLocalModel)(
    ownerEvent,
    { modelId }
  );

  assert.deepEqual(result, { modelId, approved: false });
  assert.equal(calls.filter(item => item.method === "cancel").length, 1);
  assert.equal(owner.events.at(-1).event.type, "cancelled");
  assert.equal(approvedModelIds.has(modelId), false);
  await host.dispose();
});

test("CommonJS host cancels an active conversion before model approval revocation", async () => {
  const modelId = "local-rvc-model-1";
  const localApprovedModelIds = new Set([modelId]);
  const ipcMain = new FakeIpcMain();
  const owner = makeSender(31);
  const calls = [];
  let emitActiveEvent = null;
  const engine = {
    async getCapabilities() {
      return {
        adapterVersion: 1, runtimeVersion: "test", platform: "linux", architecture: "x86_64",
        dictation: false, voiceConversion: true, hardwareAcceleration: false
      };
    },
    async listInputDevices() { return []; },
    async listOutputDevices() { return []; },
    async listLocalModels() { return []; },
    async start({ sessionId, emit }) {
      calls.push({ method: "start", sessionId });
      emitActiveEvent = emit;
      emit({ version: 1, sessionId, eventSequence: 1, type: "started" });
    },
    async stop(sessionId) { calls.push({ method: "stop", sessionId }); },
    async cancel(sessionId) {
      calls.push({ method: "cancel", sessionId });
      emitActiveEvent?.({ version: 1, sessionId, eventSequence: 2, type: "cancelled" });
    },
    async dispose() { calls.push({ method: "dispose" }); }
  };
  const modelLibrary = {
    approvedModelIds: localApprovedModelIds,
    async list() { return []; },
    async approve() { throw new Error("not-used"); },
    async revoke(value) {
      assert.equal(value, modelId);
      localApprovedModelIds.delete(modelId);
      return { modelId, approved: false };
    }
  };
  const host = registerVoiceConversionIpcHostCjs({
    ipcMain,
    engine,
    isTrustedSender: event => event.sender === owner &&
      event.senderFrame?.parent === null &&
      event.senderFrame?.url === "app://brightdesk/pages.html",
    approvedModelIds: localApprovedModelIds,
    modelLibrary,
    createSessionId: () => "cjs-conversion-session"
  });
  const ownerEvent = {
    sender: owner,
    senderFrame: { parent: null, url: "app://brightdesk/pages.html" }
  };

  try {
    const startResult = await ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(ownerEvent, request());
    assert.deepEqual(startResult, { sessionId: "cjs-conversion-session" });
    assert.equal(owner.events.at(-1).event.type, "started");

    const revokeResult = await ipcMain.handlers.get(VOICE_CONVERSION_IPC.revokeLocalModel)(
      ownerEvent,
      { modelId }
    );

    assert.deepEqual(revokeResult, { modelId, approved: false });
    assert.equal(calls.filter(item => item.method === "cancel").length, 1);
    assert.equal(owner.events.at(-1).event.type, "cancelled");
    assert.equal(localApprovedModelIds.has(modelId), false);
  } finally {
    await host.dispose();
  }
});

test("trusted start forwards only approved opaque IDs and validated device/audio metadata", async () => {
  const { ipcMain, ownerEvent, calls, owner, host } = makeHost();
  const result = await ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(ownerEvent, request());
  assert.deepEqual(result, { sessionId: "conversion-session-1" });
  assert.deepEqual(calls.find(item => item.method === "start").request, request());
  assert.deepEqual(owner.events.map(item => item.event.type), ["started"]);
  assert.equal(JSON.stringify(calls).includes("modelPath"), false);
  assert.equal(JSON.stringify(calls).includes("pcm"), false);
  await host.dispose();
});

test("rejects an untrusted renderer and a subframe before touching the engine", async () => {
  const { ipcMain, otherEvent, calls, ownerEvent, host } = makeHost();
  await assert.rejects(
    ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(otherEvent, request()),
    error => error.code === "invalid-session"
  );
  await assert.rejects(
    ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(
      { ...ownerEvent, senderFrame: { parent: { url: "app://brightdesk/index.html" }, url: "app://brightdesk/pages.html" } },
      request()
    ),
    error => error.code === "invalid-session"
  );
  assert.equal(calls.some(item => item.method === "start"), false);
  await host.dispose();
});

test("rejects a model not admitted by the trusted local model catalogue", async () => {
  const { ipcMain, ownerEvent, calls, host } = makeHost();
  const invalid = request();
  invalid.modelId = "some-other-model";
  await assert.rejects(
    ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(ownerEvent, invalid),
    error => error.code === "model-unavailable"
  );
  assert.equal(calls.some(item => item.method === "start"), false);
  await host.dispose();
});

test("session stop is bound to the exact owning WebContents", async () => {
  const { ipcMain, ownerEvent, otherEvent, calls, host } = makeHost();
  await ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(ownerEvent, request());
  await assert.rejects(
    ipcMain.handlers.get(VOICE_CONVERSION_IPC.stop)(otherEvent, { sessionId: "conversion-session-1" }),
    error => error.code === "invalid-session"
  );
  assert.equal(calls.some(item => item.method === "stop"), false);
  await ipcMain.handlers.get(VOICE_CONVERSION_IPC.stop)(ownerEvent, { sessionId: "conversion-session-1" });
  assert.deepEqual(calls.filter(item => item.method === "stop").length, 1);
  await host.dispose();
});

test("owner navigation cancels its active conversion session", async () => {
  const { ipcMain, ownerEvent, calls, host, owner } = makeHost();
  await ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(ownerEvent, request());
  await host.ownerNavigated(owner.id);
  assert.equal(calls.some(item => item.method === "cancel"), true);
  assert.deepEqual(owner.events.map(item => item.event.type), ["started", "cancelled"]);
  await host.dispose();
});

test("invalid conversion events fail closed and cancel the native session", async () => {
  let invalidEmit;
  const { ipcMain, ownerEvent, calls, owner, host } = makeHost({
    async start({ sessionId, emit }) {
      emit({ version: 1, sessionId, eventSequence: 1, type: "started" });
      invalidEmit = emit;
    }
  });
  await ipcMain.handlers.get(VOICE_CONVERSION_IPC.start)(ownerEvent, request());
  assert.equal(invalidEmit({
    version: 1, sessionId: "conversion-session-1", eventSequence: 2,
    type: "metrics", inputFrames: 480, outputFrames: 480, processingMicros: 500, pcm: [1, 2, 3]
  }), false);
  assert.deepEqual(owner.events.at(-1).event.type, "failed");
  assert.equal(owner.events.at(-1).event.code, "conversion-failed");
  assert.equal(calls.some(item => item.method === "cancel"), true);
  await host.dispose();
});

test("preload exposes only the separate conversion API and filters terminal event streams", async () => {
  const ipcRenderer = new EventEmitter();
  const calls = [];
  ipcRenderer.invoke = async (channel, ...args) => {
    calls.push({ channel, args });
    if (channel === VOICE_CONVERSION_IPC.start) return { sessionId: "conversion-session-preload" };
    if (channel === VOICE_CONVERSION_IPC.approveLocalModel) {
      return { modelId: args[0]?.modelId, approved: true };
    }
    if (channel === VOICE_CONVERSION_IPC.revokeLocalModel) {
      return { modelId: args[0]?.modelId, approved: false };
    }
    if (channel === VOICE_CONVERSION_IPC.listLocalModels) return [{
      modelId: "a".repeat(64), displayName: "Local model", architecture: "v2", version: "2",
      sampleRateHz: 40000, featureDims: 768, usesF0: true, authorClaim: "", licenseClaim: "",
      sizeBytes: 1024, approved: false, approvedAt: null
    }];
    return [];
  };
  ipcRenderer.removeListener = ipcRenderer.removeListener.bind(ipcRenderer);
  const exposed = new Map();
  const bridge = exposeVoiceConversionBridge({
    contextBridge: { exposeInMainWorld: (name, value) => exposed.set(name, value) },
    ipcRenderer,
    approvedModelIds
  });
  assert.equal(exposed.has("brightdeskVoiceConversion"), true);
  assert.equal(exposed.has("brightdeskDictation"), false);
  const received = [];
  const unsubscribe = bridge.onEvent(value => received.push(value));
  const started = { version: 1, sessionId: "conversion-session-preload", eventSequence: 1, type: "started" };
  const stopped = { version: 1, sessionId: "conversion-session-preload", eventSequence: 2, type: "stopped" };
  ipcRenderer.emit(VOICE_CONVERSION_IPC.event, {}, started);
  ipcRenderer.emit(VOICE_CONVERSION_IPC.event, {}, stopped);
  ipcRenderer.emit(VOICE_CONVERSION_IPC.event, {}, {
    version: 1, sessionId: "conversion-session-preload", eventSequence: 3,
    type: "metrics", inputFrames: 10, outputFrames: 10, processingMicros: 10
  });
  assert.deepEqual(received.map(value => value.type), ["started", "stopped"]);
  const models = await bridge.listLocalModels();
  assert.equal(models.length, 1);
  assert.equal(models[0].displayName, "Local model");
  assert.equal(models[0].approved, false);
  await assert.rejects(bridge.approveLocalModel("a".repeat(64), {
    licenseConfirmed: true,
    voicePermissionConfirmed: false
  }), TypeError);
  await bridge.approveLocalModel("a".repeat(64), {
    licenseConfirmed: true,
    voicePermissionConfirmed: true
  });
  await bridge.revokeLocalModel("a".repeat(64));
  await assert.rejects(bridge.start({
    ...request(),
    modelId: "a".repeat(64)
  }), TypeError);
  await bridge.approveLocalModel("a".repeat(64), {
    licenseConfirmed: true,
    voicePermissionConfirmed: true
  });
  const startRequest = request();
  startRequest.modelId = "a".repeat(64);
  await bridge.start(startRequest);
  assert.equal(calls.at(-1).channel, VOICE_CONVERSION_IPC.start);
  assert.equal(JSON.stringify(calls.at(-1).args).includes("pcm"), false);
  unsubscribe();
});

test("preload refuses an unapproved model before invoking IPC", async () => {
  const ipcRenderer = new EventEmitter();
  ipcRenderer.invoke = async () => { throw new Error("should not be reached"); };
  const bridge = exposeVoiceConversionBridge({
    contextBridge: { exposeInMainWorld() {} },
    ipcRenderer,
    approvedModelIds
  });
  const invalid = request();
  invalid.modelId = "not-approved";
  await assert.rejects(bridge.start(invalid), TypeError);
});
