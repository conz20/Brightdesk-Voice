import test from "node:test";
import assert from "node:assert/strict";
import { registerDictationIpcHost } from "../packages/bridge-contract/host.mjs";
import { DICTATION_IPC } from "../packages/bridge-contract/channels.mjs";
import { exposeDictationBridge } from "../packages/bridge-contract/preload.mjs";

class FakeIpcMain {
  handlers = new Map();
  handle(channel, handler) {
    if (this.handlers.has(channel)) throw new Error("duplicate handler");
    this.handlers.set(channel, handler);
  }
  removeHandler(channel) { this.handlers.delete(channel); }
  invoke(channel, event, payload) {
    const handler = this.handlers.get(channel);
    if (!handler) throw new Error("missing handler");
    return handler(event, payload);
  }
}

class FakeSender {
  constructor(id) { this.id = id; this.events = []; this.destroyed = false; }
  send(channel, event) { if (!this.destroyed) this.events.push({ channel, event }); }
  isDestroyed() { return this.destroyed; }
}

class FakeEngine {
  devices = [{ deviceId: "default-mic", label: "System default", isSystemDefault: true }];
  starts = [];
  stops = [];
  cancels = [];
  async listInputDevices() { return this.devices; }
  async start({ sessionId, request, emit }) {
    this.starts.push({ sessionId, request });
    this.activeEmit = emit;
    emit({ version: 1, sessionId, eventSequence: 1, type: "started", recognitionMode: "utterance" });
  }
  async stop(sessionId) {
    this.stops.push(sessionId);
    this.activeEmit?.({ version: 1, sessionId, eventSequence: 2, type: "stopped" });
  }
  async cancel(sessionId) {
    this.cancels.push(sessionId);
    this.activeEmit?.({ version: 1, sessionId, eventSequence: 2, type: "cancelled" });
  }
}

function setup() {
  const ipcMain = new FakeIpcMain();
  const engine = new FakeEngine();
  const sender = new FakeSender(1001);
  const host = registerDictationIpcHost({
    ipcMain,
    engine,
    approvedLanguageTags: new Set(["en-AU", "en-US"]),
    isTrustedSender: (event) => event.senderFrame?.url === "app://brightdesk/index.html",
    createSessionId: () => "session-test-01"
  });
  const event = { sender, senderFrame: { url: "app://brightdesk/index.html", parent: null } };
  return { ipcMain, engine, sender, host, event };
}

const request = {
  languageTag: "en-AU",
  device: { kind: "system-default" }
};

test("main host registers only dedicated V1 channels and sanitizes device results", async () => {
  const { ipcMain, event, host } = setup();
  const devices = await ipcMain.invoke(DICTATION_IPC.listInputDevices, event);
  assert.deepEqual(devices, [{ deviceId: "default-mic", label: "System default", isSystemDefault: true }]);
  assert.equal(ipcMain.handlers.size, 4);
  await host.dispose();
  assert.equal(ipcMain.handlers.size, 0);
});

test("main host rejects untrusted renderer frames before device enumeration", async () => {
  const { ipcMain, event, engine } = setup();
  const untrusted = { ...event, senderFrame: { url: "https://example.invalid" } };
  await assert.rejects(ipcMain.invoke(DICTATION_IPC.listInputDevices, untrusted), (e) => e.code === "invalid-session");
  assert.equal(engine.devices.length, 1);
});

test("main host allows one active session per product process", async () => {
  const { ipcMain, event, engine } = setup();
  const accepted = await ipcMain.invoke(DICTATION_IPC.start, event, request);
  assert.equal(accepted.sessionId, "session-test-01");
  const otherSender = new FakeSender(1002);
  const otherEvent = { sender: otherSender, senderFrame: event.senderFrame };
  await assert.rejects(ipcMain.invoke(DICTATION_IPC.start, otherEvent, request),
    (e) => e.code === "session-already-active");
  assert.equal(engine.starts.length, 1);
});

test("main host sends only validated text/state events to the owning renderer", async () => {
  const { ipcMain, event, sender } = setup();
  await ipcMain.invoke(DICTATION_IPC.start, event, request);
  assert.equal(sender.events.length, 1);
  assert.equal(sender.events[0].channel, DICTATION_IPC.event);
  assert.deepEqual(sender.events[0].event, {
    version: 1, sessionId: "session-test-01", eventSequence: 1,
    type: "started", recognitionMode: "utterance"
  });
});

test("main host makes stop idempotent after a terminal event", async () => {
  const { ipcMain, event, engine } = setup();
  const accepted = await ipcMain.invoke(DICTATION_IPC.start, event, request);
  await ipcMain.invoke(DICTATION_IPC.stop, event, { sessionId: accepted.sessionId });
  await ipcMain.invoke(DICTATION_IPC.stop, event, { sessionId: accepted.sessionId });
  assert.equal(engine.stops.length, 1);
});

test("main host cancels when the owning renderer is destroyed", async () => {
  const { ipcMain, event, engine, host } = setup();
  const accepted = await ipcMain.invoke(DICTATION_IPC.start, event, request);
  await host.ownerDestroyed(event.sender.id);
  assert.deepEqual(engine.cancels, [accepted.sessionId]);
  await ipcMain.invoke(DICTATION_IPC.stop, event, { sessionId: accepted.sessionId });
});

test("preload exposes a narrow API without exposing ipcRenderer", async () => {
  let exposedName;
  let exposedValue;
  const handlers = new Map();
  const calls = [];
  const ipcRenderer = {
    invoke: async (...args) => { calls.push(args); return { sessionId: "session-preload" }; },
    on: (channel, listener) => handlers.set(channel, listener),
    removeListener: (channel) => handlers.delete(channel)
  };
  const contextBridge = {
    exposeInMainWorld(name, value) { exposedName = name; exposedValue = value; }
  };
  const bridge = exposeDictationBridge({
    contextBridge, ipcRenderer, approvedLanguageTags: new Set(["en-AU"])
  });
  assert.equal(exposedName, "brightdeskDictation");
  assert.equal(exposedValue, bridge);
  assert.deepEqual(Object.keys(bridge).sort(), ["cancel", "listInputDevices", "onEvent", "start", "stop"]);
  assert.equal(Object.hasOwn(bridge, "ipcRenderer"), false);
  await bridge.start(request);
  assert.equal(calls[0][0], DICTATION_IPC.start);
  await assert.rejects(bridge.start({ ...request, languageTag: "fr-FR" }), TypeError);
});

test("preload subscribes safely, validates event sequence and supports cleanup", () => {
  let listener;
  let exposed;
  const ipcRenderer = {
    invoke: async () => [],
    on: (_channel, cb) => { listener = cb; },
    removeListener: () => { listener = null; }
  };
  const contextBridge = { exposeInMainWorld: (_name, value) => { exposed = value; } };
  exposeDictationBridge({ contextBridge, ipcRenderer, approvedLanguageTags: new Set(["en-AU"]) });
  const received = [];
  const unsubscribe = exposed.onEvent((e) => received.push(e));
  listener({}, { version: 1, sessionId: "s", eventSequence: 1, type: "started", recognitionMode: "utterance" });
  listener({}, { version: 1, sessionId: "s", eventSequence: 3, type: "stopped" });
  listener({}, { version: 1, sessionId: "s", eventSequence: 2, type: "partial", segmentId: "p", revision: 1, text: "bad" });
  assert.deepEqual(received.map(e => e.type), ["started", "stopped"]);
  unsubscribe();
  assert.equal(listener, null);
});

test("preload accepts terminal startup failures before a started event", () => {
  let listener;
  let exposed;
  const ipcRenderer = {
    invoke: async () => [],
    on: (_channel, cb) => { listener = cb; },
    removeListener: () => { listener = null; }
  };
  const contextBridge = { exposeInMainWorld: (_name, value) => { exposed = value; } };
  exposeDictationBridge({ contextBridge, ipcRenderer, approvedLanguageTags: new Set(["en-AU"]) });
  const received = [];
  const unsubscribe = exposed.onEvent((e) => received.push(e));
  listener({}, { version: 1, sessionId: "s", eventSequence: 1, type: "failed", code: "permission-denied" });
  assert.deepEqual(received.map(e => e.type), ["failed"]);
  unsubscribe();
});

test("main host rejects subframes even when they use the trusted application URL", async () => {
  const { ipcMain, event } = setup();
  const subframe = {
    ...event,
    senderFrame: { url: "app://brightdesk/index.html", parent: { url: "app://brightdesk/index.html" } }
  };
  await assert.rejects(
    ipcMain.invoke(DICTATION_IPC.listInputDevices, subframe),
    error => error.code === "invalid-session"
  );
});

test("preload ignores events for a session after its terminal event", () => {
  let listener;
  let exposed;
  const ipcRenderer = {
    invoke: async () => [],
    on: (_channel, callback) => { listener = callback; },
    removeListener: () => { listener = null; }
  };
  const contextBridge = { exposeInMainWorld: (_name, value) => { exposed = value; } };
  exposeDictationBridge({ contextBridge, ipcRenderer, approvedLanguageTags: new Set(["en-AU"]) });
  const received = [];
  const unsubscribe = exposed.onEvent(event => received.push(event));
  listener({}, { version: 1, sessionId: "terminal-session", eventSequence: 1, type: "failed", code: "capture-failed" });
  listener({}, { version: 1, sessionId: "terminal-session", eventSequence: 2, type: "started", recognitionMode: "utterance" });
  assert.deepEqual(received.map(event => event.type), ["failed"]);
  unsubscribe();
});


test("main host cancels an owned session when its main frame navigates away", async () => {
  const { ipcMain, event, engine, host } = setup();
  const accepted = await ipcMain.invoke(DICTATION_IPC.start, event, request);
  await host.ownerNavigated(event.sender.id);
  assert.deepEqual(engine.cancels, [accepted.sessionId]);
  await ipcMain.invoke(DICTATION_IPC.stop, event, { sessionId: accepted.sessionId });
  assert.equal(engine.stops.length, 0);
});

