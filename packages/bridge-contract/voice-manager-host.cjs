"use strict";

const path = require("node:path");
const fs = require("node:fs/promises");
const { randomUUID } = require("node:crypto");
const { createNativeVoiceEngineAdapter } = require("./native-engine.cjs");
const { registerVoiceConversionIpcHost } = require("./conversion-host.cjs");
const { createLocalVoiceModelLibrary } = require("./model-library.cjs");
const {
  OPEN_MANAGER_CHANNEL,
  OPEN_MODELS_FOLDER_CHANNEL,
  IMPORT_LOCAL_MODEL_CHANNEL
} = require("./voice-manager-channels.cjs");

const MAX_MODEL_FILE_BYTES = 8 * 1024 * 1024 * 1024;
const SUPPORTED_MODEL_EXTENSIONS = new Set([".vfr", ".vfrm"]);

function safeModelError(code) {
  const error = new Error(code);
  error.code = code;
  return error;
}

function isWithinDirectory(root, file) {
  const relative = path.relative(root, file);
  return relative === "" || (
    relative !== ".." &&
    !relative.startsWith(".." + path.sep) &&
    !path.isAbsolute(relative)
  );
}

function nativeHostFilename(platform = process.platform) {
  return platform === "win32"
    ? "brightdesk-voice-native-host.exe"
    : "brightdesk-voice-native-host";
}

function resolveSharedVoiceDataDirectory(app, platform = process.platform, environment = process.env) {
  if (!app || typeof app.getPath !== "function") {
    throw new TypeError("Electron app.getPath is required");
  }
  if (platform === "win32") {
    const winPath = path.win32;
    const localAppData = environment.LOCALAPPDATA;
    const base = typeof localAppData === "string" && winPath.isAbsolute(localAppData)
      ? localAppData
      : winPath.join(winPath.dirname(app.getPath("appData")), "Local");
    return winPath.join(base, "Brightdesk", "Voice");
  }
  if (platform === "darwin") {
    return path.posix.join(app.getPath("appData"), "Brightdesk", "Voice");
  }
  if (platform === "linux") {
    const posixPath = path.posix;
    const home = app.getPath("home");
    const xdgDataHome = environment.XDG_DATA_HOME;
    const base = typeof xdgDataHome === "string" && posixPath.isAbsolute(xdgDataHome)
      ? xdgDataHome
      : posixPath.join(home, ".local", "share");
    return posixPath.join(base, "Brightdesk", "Voice");
  }
  throw new Error("Brightdesk Voice storage is not supported on " + platform);
}

function createVoiceManagerHost({
  electron,
  productName = "Brightdesk",
  getMainWindow,
  nativeHostPath,
  modelDirectoryPath,
  consentStorePath,
  environment = process.env,
  createNativeAdapter = createNativeVoiceEngineAdapter
}) {
  if (!electron?.app || !electron?.BrowserWindow || !electron?.ipcMain ||
      typeof electron.ipcMain.handle !== "function" ||
      typeof electron.ipcMain.removeHandler !== "function") {
    throw new TypeError("Electron app, BrowserWindow and ipcMain are required");
  }
  if (typeof getMainWindow !== "function") {
    throw new TypeError("getMainWindow is required to bind the manager to its owning app window");
  }

  const { app, BrowserWindow, ipcMain, systemPreferences, shell } = electron;
  const packageRoot = __dirname;
  const resourcesRoot = process.resourcesPath || app.getAppPath();
  const executablePath = nativeHostPath || path.join(
    resourcesRoot,
    "native-host",
    nativeHostFilename()
  );
  const sharedVoiceDataDirectory = resolveSharedVoiceDataDirectory(app, process.platform, environment);
  const modelRoot = modelDirectoryPath || path.join(sharedVoiceDataDirectory, "models");
  const approvalsPath = consentStorePath || path.join(sharedVoiceDataDirectory, "model-consent.json");

  let managerWindow = null;
  let managerHost = null;
  let nativeAdapter = null;
  let openPromise = null;
  let disposed = false;

  const trustedManagerSender = event => {
    const frame = event?.senderFrame;
    return Boolean(
      managerWindow &&
      !managerWindow.isDestroyed() &&
      event.sender === managerWindow.webContents &&
      frame?.isMainFrame === true
    );
  };

  async function makeManager() {
    if (disposed) throw new Error("shutdown-failed");
    if (managerWindow && !managerWindow.isDestroyed()) {
      managerWindow.show();
      managerWindow.focus();
      return managerWindow;
    }

    await fs.mkdir(modelRoot, { recursive: true, mode: 0o700 });
    const approvedModelIds = new Set();
    nativeAdapter = createNativeAdapter({
      executablePath,
      modelDirectory: modelRoot,
      environment,
      approvedModelIds
    });

    const engine = Object.freeze({
      ...nativeAdapter.voiceConversion,
      dispose: () => nativeAdapter?.dispose()
    });

    const modelLibrary = createLocalVoiceModelLibrary({
      storagePath: approvalsPath,
      approvedModelIds,
      modelsProvider: () => engine.listLocalModels()
    });

    managerWindow = new BrowserWindow({
      width: 920,
      height: 760,
      minWidth: 760,
      minHeight: 620,
      title: productName + " Voice Conversion",
      autoHideMenuBar: true,
      backgroundColor: "#f4f6f8",
      webPreferences: {
        preload: path.join(packageRoot, "manager-preload.cjs"),
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: true
      }
    });

    const current = managerWindow;
    managerHost = registerVoiceConversionIpcHost({
      ipcMain,
      engine,
      isTrustedSender: event => event.sender === current.webContents &&
        event.senderFrame?.isMainFrame === true,
      approvedModelIds,
      modelLibrary,
      armMicrophone: async () => {
        if (process.platform !== "darwin") return true;
        if (!systemPreferences || typeof systemPreferences.askForMediaAccess !== "function") {
          return false;
        }
        return systemPreferences.askForMediaAccess("microphone");
      }
    });

    ipcMain.handle(OPEN_MODELS_FOLDER_CHANNEL, async event => {
      if (!trustedManagerSender(event)) throw new Error("invalid-session");
      if (!shell || typeof shell.openPath !== "function") throw new Error("model-unavailable");
      const result = await shell.openPath(modelRoot);
      if (result) throw new Error("model-unavailable");
      return { opened: true };
    });

    ipcMain.handle(IMPORT_LOCAL_MODEL_CHANNEL, async event => {
      if (!trustedManagerSender(event)) throw safeModelError("invalid-session");
      if (!electron.dialog || typeof electron.dialog.showOpenDialog !== "function") {
        throw safeModelError("model-unavailable");
      }
      const selection = await electron.dialog.showOpenDialog(managerWindow, {
        title: "Import a Brightdesk Voice model",
        buttonLabel: "Import model",
        properties: ["openFile"],
        filters: [{
          name: "Brightdesk Voice model",
          extensions: ["vfr", "vfrm"]
        }]
      });
      if (!selection || selection.canceled === true) {
        return { imported: false, cancelled: true };
      }
      if (!Array.isArray(selection.filePaths) || selection.filePaths.length !== 1 ||
          typeof selection.filePaths[0] !== "string" || selection.filePaths[0].length === 0) {
        throw safeModelError("model-invalid");
      }
      return importLocalModelFile(selection.filePaths[0]);
    });

    async function importLocalModelFile(selectedPath) {
      let sourcePath;
      try {
        sourcePath = await fs.realpath(selectedPath);
      } catch {
        throw safeModelError("model-invalid");
      }
      const extension = path.extname(sourcePath).toLowerCase();
      if (!SUPPORTED_MODEL_EXTENSIONS.has(extension)) {
        throw safeModelError("model-invalid");
      }
      let sourceStats;
      try {
        sourceStats = await fs.stat(sourcePath);
      } catch {
        throw safeModelError("model-invalid");
      }
      if (!sourceStats.isFile() || sourceStats.size < 1) {
        throw safeModelError("model-invalid");
      }
      if (sourceStats.size > MAX_MODEL_FILE_BYTES) {
        throw safeModelError("resource-limit");
      }

      let beforeModels;
      try {
        beforeModels = await engine.listLocalModels();
      } catch (error) {
        throw error;
      }
      if (!Array.isArray(beforeModels) || beforeModels.length > 64) {
        throw safeModelError("model-unavailable");
      }
      const beforeIds = new Set(beforeModels.map(model => model?.modelId).filter(
        modelId => typeof modelId === "string"
      ));

      const canonicalModelRoot = await fs.realpath(modelRoot).catch(() => {
        throw safeModelError("model-unavailable");
      });
      if (isWithinDirectory(canonicalModelRoot, sourcePath)) {
        return { imported: false, alreadyPresent: true };
      }

      const temporaryPath = path.join(canonicalModelRoot, "." + randomUUID() + ".importing");
      const destinationPath = path.join(canonicalModelRoot, randomUUID() + extension);
      try {
        await fs.copyFile(sourcePath, temporaryPath);
        await fs.chmod(temporaryPath, 0o600);
        await fs.rename(temporaryPath, destinationPath);

        const afterModels = await engine.listLocalModels();
        if (!Array.isArray(afterModels) || afterModels.length > 64) {
          throw safeModelError("model-unavailable");
        }
        const newModels = afterModels.filter(model =>
          typeof model?.modelId === "string" &&
          /^[a-f0-9]{64}$/u.test(model.modelId) &&
          !beforeIds.has(model.modelId)
        );
        if (newModels.length !== 1) {
          throw safeModelError("model-invalid");
        }
        return {
          imported: true,
          modelId: newModels[0].modelId,
          displayName: typeof newModels[0].displayName === "string"
            ? newModels[0].displayName.slice(0, 160)
            : "Local voice model"
        };
      } catch (error) {
        await fs.rm(destinationPath, { force: true }).catch(() => {});
        if (error?.code === "model-invalid" || error?.code === "model-unavailable" ||
            error?.code === "session-already-active") {
          throw error;
        }
        throw safeModelError("model-unavailable");
      } finally {
        await fs.rm(temporaryPath, { force: true }).catch(() => {});
      }
    }

    current.webContents.on("will-navigate", event => event.preventDefault());
    current.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
    current.webContents.on("destroyed", () => {
      void managerHost?.ownerDestroyed(current.webContents.id);
    });
    current.on("closed", () => {
      if (managerWindow === current) managerWindow = null;
      ipcMain.removeHandler(OPEN_MODELS_FOLDER_CHANNEL);
      ipcMain.removeHandler(IMPORT_LOCAL_MODEL_CHANNEL);
      const host = managerHost;
      const adapter = nativeAdapter;
      managerHost = null;
      nativeAdapter = null;
      void host?.dispose().catch(() => {});
      if (!host) void adapter?.dispose().catch(() => {});
    });

    await current.loadFile(path.join(packageRoot, "conversion-manager.html"));
    return current;
  }

  ipcMain.handle(OPEN_MANAGER_CHANNEL, async event => {
    const mainWindow = getMainWindow();
    const frame = event?.senderFrame;
    if (!mainWindow || mainWindow.isDestroyed() ||
        event.sender !== mainWindow.webContents || frame?.isMainFrame !== true) {
      throw new Error("invalid-session");
    }
    if (openPromise) {
      await openPromise;
      managerWindow?.show();
      managerWindow?.focus();
      return { opened: true };
    }
    openPromise = makeManager();
    try {
      await openPromise;
      return { opened: true };
    } finally {
      openPromise = null;
    }
  });

  return Object.freeze({
    openChannel: OPEN_MANAGER_CHANNEL,
    async dispose() {
      if (disposed) return;
      disposed = true;
      ipcMain.removeHandler(OPEN_MANAGER_CHANNEL);
      ipcMain.removeHandler(OPEN_MODELS_FOLDER_CHANNEL);
      ipcMain.removeHandler(IMPORT_LOCAL_MODEL_CHANNEL);
      const current = managerWindow;
      managerWindow = null;
      const host = managerHost;
      const adapter = nativeAdapter;
      managerHost = null;
      nativeAdapter = null;
      if (current && !current.isDestroyed()) current.destroy();
      if (host) await host.dispose().catch(() => {});
      else await adapter?.dispose?.().catch(() => {});
    }
  });
}

module.exports = {
  createVoiceManagerHost,
  OPEN_MANAGER_CHANNEL,
  OPEN_MODELS_FOLDER_CHANNEL,
  IMPORT_LOCAL_MODEL_CHANNEL,
  nativeHostFilename,
  resolveSharedVoiceDataDirectory
};
