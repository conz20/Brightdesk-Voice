"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const path = require("node:path");
const os = require("node:os");
const fs = require("node:fs/promises");
const {
  createVoiceManagerHost,
  OPEN_MANAGER_CHANNEL,
  OPEN_MODELS_FOLDER_CHANNEL,
  resolveSharedVoiceDataDirectory
} = require("../packages/bridge-contract/voice-manager-host.cjs");

class FakeWebContents extends EventEmitter {
  constructor(id) {
    super();
    this.id = id;
    this.destroyed = false;
  }
  isDestroyed() { return this.destroyed; }
  setWindowOpenHandler(handler) { this.windowOpenHandler = handler; }
}

class FakeBrowserWindow extends EventEmitter {
  static created = [];
  constructor(options) {
    super();
    this.options = options;
    this.webContents = new FakeWebContents(FakeBrowserWindow.created.length + 100);
    this.destroyed = false;
    this.visible = false;
    FakeBrowserWindow.created.push(this);
  }
  isDestroyed() { return this.destroyed; }
  async loadFile(file) { this.loadedFile = file; }
  show() { this.visible = true; }
  focus() { this.focused = true; }
  destroy() {
    if (this.destroyed) return;
    this.destroyed = true;
    this.webContents.destroyed = true;
    this.webContents.emit("destroyed");
    this.emit("closed");
  }
}

function makeIpcMain() {
  const handlers = new Map();
  return {
    handlers,
    handle(channel, handler) {
      if (handlers.has(channel)) throw new Error("duplicate IPC handler: " + channel);
      handlers.set(channel, handler);
    },
    removeHandler(channel) { handlers.delete(channel); }
  };
}

async function assertModelRootEmpty(modelRoot) {
  let entries;
  try {
    entries = await fs.readdir(modelRoot);
  } catch (error) {
    if (error?.code === "ENOENT") return;
    throw error;
  }
  assert.deepEqual(entries, []);
}

async function makeHost(options = {}) {
  const userData = await fs.mkdtemp(path.join(os.tmpdir(), "brightdesk-voice-host-"));
  FakeBrowserWindow.created = [];
  const ipcMain = makeIpcMain();
  const mainWindow = {
    isDestroyed: () => false,
    webContents: new FakeWebContents(11)
  };
  const openedPaths = [];
  const dialogCalls = [];
  const dialog = {
    async showOpenDialog(_window, config) {
      dialogCalls.push(config);
      return options.dialogResult || { canceled: true, filePaths: [] };
    }
  };
  const createNativeAdapter = options.createNativeAdapter || (() => ({
    voiceConversion: {
      async getCapabilities() {
        return {
          adapterVersion: 1, runtimeVersion: "test", platform: "linux", architecture: "x86_64",
          dictation: false, voiceConversion: true, hardwareAcceleration: false
        };
      },
      async listInputDevices() { return []; },
      async listOutputDevices() { return []; },
      async listLocalModels() { return options.listLocalModels ? options.listLocalModels() : []; },
      async start() { return { accepted: true }; },
      async stop() { return { stopped: true }; },
      async cancel() { return { cancelled: true }; }
    },
    async dispose() {}
  }));
  const electron = {
    app: {
      getPath(name) {
        if (name === "home") return userData;
        if (name === "appData") return userData;
        if (name === "userData") return path.join(userData, "Brightdesk Pages");
        return userData;
      },
      getAppPath() { return userData; }
    },
    BrowserWindow: FakeBrowserWindow,
    ipcMain,
    systemPreferences: { async askForMediaAccess() { return true; } },
    shell: { async openPath(value) { openedPaths.push(value); return ""; } },
    dialog
  };
  const environment = {
    ...process.env,
    LOCALAPPDATA: path.join(userData, "LocalAppData"),
    XDG_DATA_HOME: path.join(userData, ".local", "share")
  };
  const modelRoot = path.join(
    resolveSharedVoiceDataDirectory(electron.app, process.platform, environment),
    "models"
  );
  const service = createVoiceManagerHost({
    electron,
    productName: "Brightdesk Pages",
    getMainWindow: () => mainWindow,
    nativeHostPath: path.join(userData, "native-host", "brightdesk-voice-native-host"),
    environment,
    createNativeAdapter
  });
  const mainEvent = {
    sender: mainWindow.webContents,
    senderFrame: { parent: null, url: "app://brightdesk/pages.html" }
  };
  return { service, ipcMain, mainWindow, mainEvent, electron, openedPaths, dialogCalls, userData, modelRoot };
}

test("manager is created only for the owning product main frame", async () => {
  const value = await makeHost();
  try {
    await assert.rejects(
      value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL)({
        sender: { id: 22 },
        senderFrame: { parent: null, url: "app://brightdesk/pages.html" }
      }),
      /invalid-session/
    );
    assert.equal(FakeBrowserWindow.created.length, 0);

    assert.deepEqual(
      await value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL)(value.mainEvent),
      { opened: true }
    );
    assert.equal(FakeBrowserWindow.created.length, 1);
    const managerWindow = FakeBrowserWindow.created[0];
    assert.equal(managerWindow.options.webPreferences.contextIsolation, true);
    assert.equal(managerWindow.options.webPreferences.nodeIntegration, false);
    assert.equal(managerWindow.options.webPreferences.sandbox, true);
    assert.ok(managerWindow.loadedFile.endsWith("conversion-manager.html"));
  } finally {
    FakeBrowserWindow.created.at(-1)?.destroy();
    await value.service.dispose();
    await fs.rm(value.userData, { recursive: true, force: true });
  }
});

test("model folder can be opened only by the trusted manager frame", async () => {
  const value = await makeHost();
  try {
    await value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL)(value.mainEvent);
    const managerWindow = FakeBrowserWindow.created[0];
    const openFolder = value.ipcMain.handlers.get(OPEN_MODELS_FOLDER_CHANNEL);
    await assert.rejects(
      openFolder({ sender: value.mainWindow.webContents, senderFrame: { parent: null } }),
      /invalid-session/
    );
    assert.deepEqual(
      await openFolder({
        sender: managerWindow.webContents,
        senderFrame: { parent: null, url: managerWindow.loadedFile }
      }),
      { opened: true }
    );
    assert.equal(value.openedPaths.length, 1);
    assert.equal(
      value.openedPaths[0],
      value.modelRoot
    );
  } finally {
    FakeBrowserWindow.created.at(-1)?.destroy();
    await value.service.dispose();
    await fs.rm(value.userData, { recursive: true, force: true });
  }
});

test("open manager focuses an existing window instead of creating duplicates", async () => {
  const value = await makeHost();
  try {
    const handler = value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL);
    await handler(value.mainEvent);
    const first = FakeBrowserWindow.created[0];
    await handler(value.mainEvent);
    assert.equal(FakeBrowserWindow.created.length, 1);
    assert.equal(first.visible, true);
    assert.equal(first.focused, true);
  } finally {
    FakeBrowserWindow.created.at(-1)?.destroy();
    await value.service.dispose();
    await fs.rm(value.userData, { recursive: true, force: true });
  }
});

test("voice model storage is shared in platform-local Brightdesk data directories", () => {
  const windowsApp = {
    getPath(name) {
      if (name === "appData") return "C:\\Users\\Conz\\AppData\\Roaming";
      if (name === "home") return "C:\\Users\\Conz";
      throw new Error("unexpected path: " + name);
    }
  };
  assert.equal(
    resolveSharedVoiceDataDirectory(windowsApp, "win32", {
      LOCALAPPDATA: "C:\\Users\\Conz\\AppData\\Local"
    }),
    "C:\\Users\\Conz\\AppData\\Local\\Brightdesk\\Voice"
  );

  const macApp = {
    getPath(name) {
      if (name === "appData") return "/Users/conz/Library/Application Support";
      if (name === "home") return "/Users/conz";
      throw new Error("unexpected path: " + name);
    }
  };
  assert.equal(
    resolveSharedVoiceDataDirectory(macApp, "darwin", {}),
    "/Users/conz/Library/Application Support/Brightdesk/Voice"
  );

  const linuxApp = {
    getPath(name) {
      if (name === "appData") return "/home/conz/.config";
      if (name === "home") return "/home/conz";
      throw new Error("unexpected path: " + name);
    }
  };
  assert.equal(
    resolveSharedVoiceDataDirectory(linuxApp, "linux", {}),
    "/home/conz/.local/share/Brightdesk/Voice"
  );
  assert.equal(
    resolveSharedVoiceDataDirectory(linuxApp, "linux", {
      XDG_DATA_HOME: "/mnt/local-data"
    }),
    "/mnt/local-data/Brightdesk/Voice"
  );
});


test("local model import accepts a complete runtime-recognised VFRM through the trusted native file picker", async () => {
  const sourceDirectory = await fs.mkdtemp(path.join(os.tmpdir(), "brightdesk-voice-source-"));
  const sourcePath = path.join(sourceDirectory, "voice-model.vfrm");
  await fs.writeFile(sourcePath, "complete local vfrm");
  let catalogueCalls = 0;
  const model = {
    modelId: "a".repeat(64),
    displayName: "Test local voice",
    architecture: "RVC",
    version: "v2",
    sampleRateHz: 40000,
    featureDims: 256,
    usesF0: true,
    authorClaim: "",
    licenseClaim: "",
    sizeBytes: Buffer.byteLength("complete local vfrm")
  };
  const value = await makeHost({
    dialogResult: { canceled: false, filePaths: [sourcePath] },
    listLocalModels: async () => {
      catalogueCalls += 1;
      return catalogueCalls === 1 ? [] : [model];
    }
  });
  try {
    await value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL)(value.mainEvent);
    const managerWindow = FakeBrowserWindow.created[0];
    const importModel = value.ipcMain.handlers.get("brightdesk:voice-conversion:import-model");
    await assert.rejects(
      importModel({
        sender: value.mainWindow.webContents,
        senderFrame: { parent: null }
      }),
      /invalid-session/
    );
    assert.equal(value.dialogCalls.length, 0);

    const result = await importModel({
      sender: managerWindow.webContents,
      senderFrame: { parent: null, url: managerWindow.loadedFile }
    });
    assert.deepEqual(result, {
      imported: true,
      modelId: model.modelId,
      displayName: model.displayName
    });
    assert.equal(value.dialogCalls.length, 1);
    assert.deepEqual(value.dialogCalls[0].properties, ["openFile"]);
    assert.deepEqual(value.dialogCalls[0].filters, [{
      name: "Brightdesk Voice model",
      extensions: ["vfr", "vfrm"]
    }]);
    assert.equal(catalogueCalls, 2);

    const importedFiles = await fs.readdir(value.modelRoot);
    assert.equal(importedFiles.length, 1);
    assert.match(importedFiles[0], /^[0-9a-f-]{36}\.vfrm$/u);
    assert.equal(await fs.readFile(path.join(value.modelRoot, importedFiles[0]), "utf8"), "complete local vfrm");
  } finally {
    FakeBrowserWindow.created.at(-1)?.destroy();
    await value.service.dispose();
    await fs.rm(value.userData, { recursive: true, force: true });
    await fs.rm(sourceDirectory, { recursive: true, force: true });
  }
});

test("local model import rejects unsupported extensions before copying files", async () => {
  const sourceDirectory = await fs.mkdtemp(path.join(os.tmpdir(), "brightdesk-voice-source-"));
  const sourcePath = path.join(sourceDirectory, "voice-model.pth");
  await fs.writeFile(sourcePath, "raw checkpoint is not a complete VFRM package");
  const value = await makeHost({
    dialogResult: { canceled: false, filePaths: [sourcePath] }
  });
  try {
    await value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL)(value.mainEvent);
    const managerWindow = FakeBrowserWindow.created[0];
    const importModel = value.ipcMain.handlers.get("brightdesk:voice-conversion:import-model");
    await assert.rejects(
      importModel({
        sender: managerWindow.webContents,
        senderFrame: { parent: null, url: managerWindow.loadedFile }
      }),
      error => error?.code === "model-invalid"
    );
    await assertModelRootEmpty(value.modelRoot);
  } finally {
    FakeBrowserWindow.created.at(-1)?.destroy();
    await value.service.dispose();
    await fs.rm(value.userData, { recursive: true, force: true });
    await fs.rm(sourceDirectory, { recursive: true, force: true });
  }
});

test("cancelled model import does not touch the model library", async () => {
  const value = await makeHost();
  try {
    await value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL)(value.mainEvent);
    const managerWindow = FakeBrowserWindow.created[0];
    const importModel = value.ipcMain.handlers.get("brightdesk:voice-conversion:import-model");
    assert.deepEqual(
      await importModel({
        sender: managerWindow.webContents,
        senderFrame: { parent: null, url: managerWindow.loadedFile }
      }),
      { imported: false, cancelled: true }
    );
    await assertModelRootEmpty(value.modelRoot);
  } finally {
    FakeBrowserWindow.created.at(-1)?.destroy();
    await value.service.dispose();
    await fs.rm(value.userData, { recursive: true, force: true });
  }
});

test("unrecognised model packages are removed after native catalog validation", async () => {
  const sourceDirectory = await fs.mkdtemp(path.join(os.tmpdir(), "brightdesk-voice-source-"));
  const sourcePath = path.join(sourceDirectory, "invalid.vfrm");
  await fs.writeFile(sourcePath, "not a complete model package");
  const value = await makeHost({
    dialogResult: { canceled: false, filePaths: [sourcePath] },
    listLocalModels: async () => []
  });
  try {
    await value.ipcMain.handlers.get(OPEN_MANAGER_CHANNEL)(value.mainEvent);
    const managerWindow = FakeBrowserWindow.created[0];
    const importModel = value.ipcMain.handlers.get("brightdesk:voice-conversion:import-model");
    await assert.rejects(
      importModel({
        sender: managerWindow.webContents,
        senderFrame: { parent: null, url: managerWindow.loadedFile }
      }),
      error => error?.code === "model-invalid"
    );
    await assertModelRootEmpty(value.modelRoot);
  } finally {
    FakeBrowserWindow.created.at(-1)?.destroy();
    await value.service.dispose();
    await fs.rm(value.userData, { recursive: true, force: true });
    await fs.rm(sourceDirectory, { recursive: true, force: true });
  }
});
