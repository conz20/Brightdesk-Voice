import test from "node:test";
import assert from "node:assert/strict";
import { createDictationHostController } from "../packages/bridge-contract/host-controller.mjs";

const request = Object.freeze({
  languageTag: "en-AU",
  device: Object.freeze({ kind: "system-default" })
});

function fixture(overrides = {}) {
  const sent = [];
  const owner = { id: "trusted-window" };
  const otherOwner = { id: "other-window" };
  const sender = { webContents: owner, frame: "main" };
  const otherSender = { webContents: otherOwner, frame: "main" };
  const sessions = [];
  let nextId = 0;

  const controller = createDictationHostController({
    approvedLanguageTags: new Set(["en-AU"]),
    isTrustedSender: (candidate) => candidate?.frame === "main",
    getOwnerKey: (candidate) => candidate.webContents,
    sendEvent: (target, event) => sent.push({ target, event }),
    createSessionId: () => `session-${++nextId}`,
    createSession: (options) => {
      const session = {
        options,
        start: async () => ({ recognitionMode: "streaming" }),
        stop: async () => {},
        cancel: async () => {},
        ...overrides.session
      };
      sessions.push(session);
      return session;
    },
    ...overrides.controller
  });

  return { controller, sent, owner, otherOwner, sender, otherSender, sessions };
}

test("does not create a session for an untrusted frame", async () => {
  const f = fixture();
  const result = await f.controller.start({ webContents: f.owner, frame: "child" }, request);
  assert.deepEqual(result, { ok: false, error: "permission-denied" });
  assert.equal(f.sessions.length, 0);
  assert.equal(f.sent.length, 0);
});

test("binds each session to its creating webContents, not another window", async () => {
  const f = fixture();
  const started = await f.controller.start(f.sender, request);
  assert.equal(started.ok, true);

  const denied = await f.controller.stop(f.otherSender, started.sessionId);
  assert.deepEqual(denied, { ok: false, error: "permission-denied" });
  const stopped = await f.controller.stop(f.sender, started.sessionId);
  assert.deepEqual(stopped, { ok: true });

  assert.ok(f.sent.every((entry) => entry.target === f.owner));
  assert.deepEqual(f.sent.map((entry) => entry.event.type), ["started", "stopped"]);
});

test("allows only one active dictation session per window", async () => {
  const f = fixture();
  const first = await f.controller.start(f.sender, request);
  const second = await f.controller.start({ ...f.sender }, request);
  assert.equal(first.ok, true);
  assert.deepEqual(second, { ok: false, error: "session-already-active" });
  assert.equal(f.sessions.length, 1);
});

test("rejects unapproved locales and request fields before opening a session", async () => {
  const f = fixture();
  const locale = await f.controller.start(f.sender, {
    ...request,
    languageTag: "en-US"
  });
  const privateText = await f.controller.start(f.sender, {
    ...request,
    documentText: "must never reach the host"
  });
  assert.equal(locale.ok, false);
  assert.equal(privateText.ok, false);
  assert.equal(f.sessions.length, 0);
});

test("queues early provider output and sends validated events in sequence to the owner", async () => {
  const f = fixture({
    session: {
      start: async function () {
        this.options.onEvent({
          type: "partial", segmentId: "segment-1", revision: 1, text: "hello"
        });
        return { recognitionMode: "streaming" };
      },
      stop: async function () {
        this.options.onEvent({
          type: "final", segmentId: "segment-1", revision: 2, text: "hello."
        });
      }
    }
  });
  const started = await f.controller.start(f.sender, request);
  assert.equal(started.ok, true);
  assert.deepEqual(f.sent.map((entry) => entry.event.type), ["started", "partial"]);
  assert.deepEqual(f.sent.map((entry) => entry.event.eventSequence), [1, 2]);

  assert.deepEqual(await f.controller.stop(f.sender, started.sessionId), { ok: true });
  assert.deepEqual(f.sent.map((entry) => entry.event.type), ["started", "partial", "final", "stopped"]);
  assert.deepEqual(f.sent.map((entry) => entry.event.eventSequence), [1, 2, 3, 4]);
});

test("cancels a session while startup is pending without later publishing started", async () => {
  let resolveStart;
  const startGate = new Promise((resolve) => { resolveStart = resolve; });
  const f = fixture({
    session: {
      start: () => startGate
    }
  });

  const pendingStart = f.controller.start(f.sender, request);
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(f.sessions.length, 1);
  const cancelled = await f.controller.cancel(f.sender, "session-1");
  assert.deepEqual(cancelled, { ok: true });
  resolveStart({ recognitionMode: "streaming" });
  await pendingStart;

  assert.deepEqual(f.sent.map((entry) => entry.event.type), ["cancelled"]);
  assert.equal(f.sent[0].event.eventSequence, 1);
});

test("rejects provider payloads that could smuggle audio or arbitrary fields", async () => {
  const f = fixture({
    session: {
      start: async function () {
        const accepted = this.options.onEvent({
          type: "partial", segmentId: "s", revision: 1, text: "hello", pcm: [1, 2]
        });
        assert.equal(accepted, false);
        return { recognitionMode: "streaming" };
      }
    }
  });
  const started = await f.controller.start(f.sender, request);
  assert.equal(started.ok, true);
  assert.deepEqual(f.sent.map((entry) => entry.event.type), ["started"]);
});

test("owner destruction cancels and removes its session without emitting to a dead window", async () => {
  let cancelCount = 0;
  const f = fixture({
    session: { cancel: async () => { cancelCount += 1; } }
  });
  const started = await f.controller.start(f.sender, request);
  assert.equal(started.ok, true);
  await f.controller.ownerDestroyed(f.owner);
  assert.equal(cancelCount, 1);
  assert.equal(f.sent.length, 1);
  assert.equal(await f.controller.stop(f.sender, started.sessionId).then((value) => value.error), "invalid-session");
});


test("does not publish started when cancellation wins a startup race", async () => {
  let resolveStart;
  let resolveCancel;
  const startGate = new Promise((resolve) => { resolveStart = resolve; });
  const cancelGate = new Promise((resolve) => { resolveCancel = resolve; });
  const f = fixture({
    session: {
      start: () => startGate,
      cancel: () => cancelGate
    }
  });

  const pendingStart = f.controller.start(f.sender, request);
  await Promise.resolve();
  await Promise.resolve();
  const pendingCancel = f.controller.cancel(f.sender, "session-1");
  await Promise.resolve();
  resolveStart({ recognitionMode: "streaming" });
  await pendingStart;

  assert.deepEqual(f.sent.map((entry) => entry.event.type), []);
  resolveCancel();
  assert.deepEqual(await pendingCancel, { ok: true });
  assert.deepEqual(f.sent.map((entry) => entry.event.type), ["cancelled"]);
});

test("rejects provider-supplied envelope fields as well as raw audio", async () => {
  const f = fixture({
    session: {
      start: async function () {
        const accepted = this.options.onEvent({
          type: "partial",
          sessionId: "attacker-selected-session",
          eventSequence: 1,
          segmentId: "s",
          revision: 1,
          text: "not accepted"
        });
        assert.equal(accepted, false);
        return { recognitionMode: "streaming" };
      }
    }
  });
  const started = await f.controller.start(f.sender, request);
  assert.equal(started.ok, true);
  assert.deepEqual(f.sent.map((entry) => entry.event.type), ["started"]);
});
