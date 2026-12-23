"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const { registerDictationIpcHost, DICTATION_IPC } = require("../packages/bridge-contract/host.cjs");
const { DictationEventStream, MAX_TRANSCRIPT_SEGMENTS } = require("../packages/bridge-contract/index.cjs");
const { exposeDictationBridge } = require("../packages/bridge-contract/preload.cjs");

class FakeMain {
  constructor() { this.handlers = new Map(); }
  handle(channel, handler) { this.handlers.set(channel, handler); }
  removeHandler(channel) { this.handlers.delete(channel); }
  invoke(channel, event, payload) { return this.handlers.get(channel)(event, payload); }
}
class FakeSender {
  constructor(id) { this.id = id; this.events = []; }
  send(channel, event) { this.events.push({ channel, event }); }
  isDestroyed() { return false; }
}
class FakeEngine {
  constructor() { this.cancels = []; }
  async listInputDevices() { return [{ deviceId: "system", label: "Default", isSystemDefault: true }]; }
  async start({ sessionId, emit }) {
    this.emit = emit;
    emit({ version: 1, sessionId, eventSequence: 1, type: "started", recognitionMode: "utterance" });
  }
  async stop(sessionId) { this.emit({ version: 1, sessionId, eventSequence: 2, type: "stopped" }); }
  async cancel(sessionId) { this.cancels.push(sessionId); this.emit({ version: 1, sessionId, eventSequence: 2, type: "cancelled" }); }
}
function makeHost() {
  const ipcMain = new FakeMain();
  const engine = new FakeEngine();
  const sender = new FakeSender(77);
  const event = { sender, senderFrame: { url: "app://brightdesk/index.html", parent: null } };
  const host = registerDictationIpcHost({
    ipcMain, engine,
    approvedLanguageTags: new Set(["en-AU"]),
    isTrustedSender: e => e.senderFrame?.url === "app://brightdesk/index.html",
    createSessionId: () => "cjs-session"
  });
  return { ipcMain, engine, sender, event, host };
}
const request = { languageTag: "en-AU", device: { kind: "system-default" } };

test("CommonJS main host starts and stops one owned session", async () => {
  const { ipcMain, engine, sender, event, host } = makeHost();
  const started = await ipcMain.invoke(DICTATION_IPC.start, event, request);
  assert.equal(started.sessionId, "cjs-session");
  await ipcMain.invoke(DICTATION_IPC.stop, event, { sessionId: started.sessionId });
  assert.deepEqual(sender.events.map(x => x.event.type), ["started", "stopped"]);
  await host.dispose();
  assert.equal(ipcMain.handlers.size, 0);
});

test("CommonJS host rejects a foreign origin and a second session", async () => {
  const { ipcMain, event } = makeHost();
  await assert.rejects(ipcMain.invoke(DICTATION_IPC.listInputDevices, {
    ...event, senderFrame: { url: "https://example.org" }
  }), e => e.code === "invalid-session");
  await ipcMain.invoke(DICTATION_IPC.start, event, request);
  const other = { sender: new FakeSender(78), senderFrame: event.senderFrame };
  await assert.rejects(ipcMain.invoke(DICTATION_IPC.start, other, request),
    e => e.code === "session-already-active");
});

test("CommonJS preload exposes only the typed renderer API", async () => {
  let exposed;
  const listeners = new Map();
  const ipcRenderer = {
    invoke: async () => ({ sessionId: "accepted" }),
    on: (channel, listener) => listeners.set(channel, listener),
    removeListener: channel => listeners.delete(channel)
  };
  const bridge = exposeDictationBridge({
    contextBridge: { exposeInMainWorld: (_name, value) => { exposed = value; } },
    ipcRenderer,
    approvedLanguageTags: new Set(["en-AU"])
  });
  assert.equal(bridge, exposed);
  assert.deepEqual(Object.keys(bridge).sort(), ["cancel", "listInputDevices", "onEvent", "start", "stop"]);
  await bridge.start(request);
  await assert.rejects(bridge.start({ ...request, languageTag: "fr-FR" }), TypeError);
});

test("CommonJS host rejects subframes despite a matching trusted URL", async () => {
  const { ipcMain, event } = makeHost();
  await assert.rejects(
    ipcMain.invoke(DICTATION_IPC.listInputDevices, {
      ...event,
      senderFrame: { url: "app://brightdesk/index.html", parent: { url: "app://brightdesk/index.html" } }
    }),
    error => error.code === "invalid-session"
  );
});

test("CommonJS preload ignores events after a session has terminated", () => {
  let listener;
  let exposed;
  const ipcRenderer = {
    invoke: async () => [],
    on: (_channel, callback) => { listener = callback; },
    removeListener: () => { listener = null; }
  };
  const bridge = exposeDictationBridge({
    contextBridge: { exposeInMainWorld: (_name, value) => { exposed = value; } },
    ipcRenderer,
    approvedLanguageTags: new Set(["en-AU"])
  });
  const received = [];
  const unsubscribe = bridge.onEvent(event => received.push(event));
  listener({}, { version: 1, sessionId: "terminal-session", eventSequence: 1, type: "failed", code: "capture-failed" });
  listener({}, { version: 1, sessionId: "terminal-session", eventSequence: 2, type: "started", recognitionMode: "utterance" });
  assert.deepEqual(received.map(event => event.type), ["failed"]);
  unsubscribe();
});


test("CommonJS host cancels an owned session on main-frame navigation", async () => {
  const { ipcMain, engine, event, host } = makeHost();
  const started = await ipcMain.invoke(DICTATION_IPC.start, event, request);
  await host.ownerNavigated(event.sender.id);
  assert.deepEqual(engine.cancels, [started.sessionId]);
  await ipcMain.invoke(DICTATION_IPC.stop, event, { sessionId: started.sessionId });
  assert.deepEqual(engine.cancels, [started.sessionId]);
});



test("CommonJS event stream applies the same transcript segment limit", () => {
  const stream = new DictationEventStream("cjs-bounded-session");
  assert.equal(stream.accept({
    version: 1,
    sessionId: "cjs-bounded-session",
    eventSequence: 1,
    type: "started",
    recognitionMode: "streaming"
  }).accepted, true);

  for (let index = 0; index < MAX_TRANSCRIPT_SEGMENTS; index += 1) {
    const result = stream.accept({
      version: 1,
      sessionId: "cjs-bounded-session",
      eventSequence: index + 2,
      type: "partial",
      segmentId: `segment-${index}`,
      revision: 1,
      text: "x"
    });
    assert.equal(result.accepted, true, `segment ${index} should fit within the limit`);
  }

  const rejected = stream.accept({
    version: 1,
    sessionId: "cjs-bounded-session",
    eventSequence: MAX_TRANSCRIPT_SEGMENTS + 2,
    type: "partial",
    segmentId: "one-too-many",
    revision: 1,
    text: "x"
  });
  assert.equal(rejected.accepted, false);
  assert.ok(rejected.errors.some(error => error.includes("segment limit")));
});
