"use strict";

// Brightdesk Voice dictation as the backup for a product's own dictation.
// The product keeps its own speech service; when that cannot start, its window asks
// window.brightdeskDictation instead. This registers that bridge in the main process
// against the native host and dictation pack that prepareNativeHost staged into the
// product's resources/native-host folder. Nothing launches until the window asks.

const fs = require("node:fs");
const path = require("node:path");
const { registerDictationIpcHost } = require("./host.cjs");
const { createNativeVoiceEngineAdapter } = require("./native-engine.cjs");

// The pinned Moonshine model writes down English only.
const BACKUP_LANGUAGE_TAGS = Object.freeze(["en"]);

function nativeHostFilename(platform) {
  return platform === "win32" ? "brightdesk-voice-native-host.exe" : "brightdesk-voice-native-host";
}

function backupDictationPaths(resourcesPath, platform = process.platform) {
  if (typeof resourcesPath !== "string" || !path.isAbsolute(resourcesPath)) {
    throw new TypeError("resourcesPath must be the product's absolute resources folder");
  }
  const hostDirectory = path.join(resourcesPath, "native-host");
  return Object.freeze({
    executablePath: path.join(hostDirectory, nativeHostFilename(platform)),
    dictationDirectory: path.join(hostDirectory, "dictation")
  });
}

function isFile(file) {
  try { return fs.statSync(file).isFile(); } catch { return false; }
}

function isDirectory(directory) {
  try { return fs.statSync(directory).isDirectory(); } catch { return false; }
}

function registerBackupDictation({
  ipcMain,
  resourcesPath,
  isTrustedSender,
  platform = process.platform,
  createNativeAdapter = createNativeVoiceEngineAdapter,
  registerHost = registerDictationIpcHost
}) {
  if (typeof isTrustedSender !== "function") {
    throw new TypeError("isTrustedSender is required; never trust renderer IPC by default");
  }
  const { executablePath, dictationDirectory } = backupDictationPaths(resourcesPath, platform);
  if (!isFile(executablePath) || !isDirectory(dictationDirectory)) {
    // This copy carries no backup (for example an Intel Mac, which has no dictation runtime).
    return Object.freeze({
      available: false,
      async ownerDestroyed() {},
      async ownerNavigated() {},
      async dispose() {}
    });
  }
  const engine = createNativeAdapter({ executablePath, dictationDirectory });
  const bridge = registerHost({
    ipcMain,
    engine,
    isTrustedSender,
    approvedLanguageTags: new Set(BACKUP_LANGUAGE_TAGS)
  });
  return Object.freeze({
    available: true,
    ownerDestroyed: id => bridge.ownerDestroyed(id),
    ownerNavigated: id => bridge.ownerNavigated(id),
    async dispose() {
      try { await bridge.dispose(); } finally { await engine.dispose(); }
    }
  });
}

module.exports = { registerBackupDictation, backupDictationPaths, BACKUP_LANGUAGE_TAGS };
