"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {
  registerBackupDictation,
  backupDictationPaths,
  BACKUP_LANGUAGE_TAGS
} = require("../packages/bridge-contract/dictation-backup.cjs");

function resources(withHost, withPack, platform = "linux") {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "bd-backup-"));
  const { executablePath, dictationDirectory } = backupDictationPaths(root, platform);
  fs.mkdirSync(path.dirname(executablePath), { recursive: true });
  if (withHost) fs.writeFileSync(executablePath, "host");
  if (withPack) fs.mkdirSync(dictationDirectory);
  return root;
}

function fakes() {
  const calls = { adapter: [], host: [], disposed: [] };
  const engine = { async dispose() { calls.disposed.push("engine"); } };
  const createNativeAdapter = options => { calls.adapter.push(options); return engine; };
  const registerHost = options => {
    calls.host.push(options);
    return {
      async ownerDestroyed(id) { calls.disposed.push("owner " + id); },
      async ownerNavigated(id) { calls.disposed.push("navigated " + id); },
      async dispose() { calls.disposed.push("bridge"); }
    };
  };
  return { calls, engine, createNativeAdapter, registerHost };
}

const trusted = () => true;

test("the backup uses the staged host and dictation pack, for English only", async () => {
  const root = resources(true, true);
  const f = fakes();
  const backup = registerBackupDictation({ ipcMain: {}, resourcesPath: root, isTrustedSender: trusted, platform: "linux", ...f });
  assert.equal(backup.available, true);
  assert.deepEqual(f.calls.adapter, [{
    executablePath: path.join(root, "native-host", "brightdesk-voice-native-host"),
    dictationDirectory: path.join(root, "native-host", "dictation")
  }]);
  assert.equal(f.calls.host[0].engine, f.engine);
  assert.equal(f.calls.host[0].isTrustedSender, trusted);
  assert.deepEqual([...f.calls.host[0].approvedLanguageTags], ["en"]);
  assert.deepEqual(BACKUP_LANGUAGE_TAGS, ["en"]);
  await backup.ownerDestroyed(7);
  await backup.dispose();
  assert.deepEqual(f.calls.disposed, ["owner 7", "bridge", "engine"]);
});

test("Windows looks for the .exe host", () => {
  const root = resources(true, true, "win32");
  const f = fakes();
  const backup = registerBackupDictation({ ipcMain: {}, resourcesPath: root, isTrustedSender: trusted, platform: "win32", ...f });
  assert.equal(backup.available, true);
  assert.equal(path.basename(f.calls.adapter[0].executablePath), "brightdesk-voice-native-host.exe");
});

test("a copy without the host or the pack registers nothing", async () => {
  for (const [host, pack] of [[false, true], [true, false], [false, false]]) {
    const f = fakes();
    const backup = registerBackupDictation({ ipcMain: {}, resourcesPath: resources(host, pack), isTrustedSender: trusted, platform: "linux", ...f });
    assert.equal(backup.available, false);
    assert.equal(f.calls.adapter.length, 0);
    assert.equal(f.calls.host.length, 0);
    await backup.ownerDestroyed(1);
    await backup.dispose();
  }
});

test("the backup refuses to run without a trusted-sender check or an absolute resources folder", () => {
  const f = fakes();
  assert.throws(() => registerBackupDictation({ ipcMain: {}, resourcesPath: resources(true, true), ...f }), /isTrustedSender/);
  assert.throws(() => registerBackupDictation({ ipcMain: {}, resourcesPath: "relative", isTrustedSender: trusted, ...f }), /absolute/);
});

test("the real IPC host accepts the backup engine and only English", () => {
  const root = resources(true, true);
  const handlers = new Map();
  const ipcMain = { handle: (c, h) => handlers.set(c, h), removeHandler: c => handlers.delete(c) };
  const backup = registerBackupDictation({
    ipcMain,
    resourcesPath: root,
    isTrustedSender: trusted,
    platform: "linux",
    createNativeAdapter: () => ({
      async listInputDevices() { return []; },
      async start() {},
      async stop() {},
      async cancel() {},
      async dispose() {}
    })
  });
  assert.equal(backup.available, true);
  assert.equal(handlers.size, 4);
  return backup.dispose().then(() => assert.equal(handlers.size, 0));
});
