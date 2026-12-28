# Brightdesk Voice V1 Electron bridge

This package provides a narrow Electron main/preload adapter and local native-process transport for the Brightdesk Voice V1 dictation contract. ESM and CommonJS entry points are provided so current Brightdesk CommonJS Electron applications can integrate without changing their module system.

## Security boundary

- The main process uses four fixed invoke channels and one owner-scoped event channel. It never exposes raw `ipcRenderer`, arbitrary channel forwarding, native pointers, model paths, audio buffers or document contents.
- Every main-process handler requires a caller-supplied `isTrustedSender(event)` predicate. It must validate the actual trusted app origin and frame. There is deliberately no permissive default.
- Each process may have one active dictation session. The session is bound to the exact originating `WebContents` object and ID; another window cannot stop, cancel or receive its events.
- Events are validated for V1 shape, session ID, increasing sequence, transcript segment revisions and final immutability before delivery.
- The preload exposes `window.brightdeskDictation` with only device list, start, stop, cancel and event subscription methods.
- Renderer IPC carries only device metadata, session IDs, transcript and content-free state/error events. PCM/audio and document contents are never accepted by the bridge schemas.
- The application must call `ownerDestroyed(webContents.id)` when the owning window is destroyed and `ownerNavigated(webContents.id)` before its main frame leaves the trusted editor document; call `dispose()` during host shutdown.

## Main-process registration

The trusted host must provide an engine adapter with the following methods:

- `listInputDevices()`
- `start({ sessionId, request, emit })`
- `stop(sessionId)`
- `cancel(sessionId)`

The adapter is the only boundary allowed to connect to the native Rust host. Its `emit` callback must supply complete V1 events; this package validates every event. It must not send raw audio or document content.

Example (adapt the origin check to the product's registered secure protocol; never use a broad wildcard):

```js
const { registerDictationIpcHost } = require("@brightdesk/voice/electron/main");

const bridge = registerDictationIpcHost({
  ipcMain,
  engine: trustedNativeVoiceAdapter,
  approvedLanguageTags: new Set(["en-AU"]),
  isTrustedSender(event) {
    return event.senderFrame?.parent === null &&
      event.senderFrame?.url === "app://brightdesk/index.html" &&
      event.sender === mainWindow.webContents;
  }
});

mainWindow.webContents.once("destroyed", () => {
  void bridge.ownerDestroyed(mainWindow.webContents.id);
});
mainWindow.webContents.on("did-start-navigation", (_event, _url, isInPlace, isMainFrame) => {
  if (isMainFrame && !isInPlace) void bridge.ownerNavigated(mainWindow.webContents.id);
});
app.once("before-quit", () => {
  void bridge.dispose();
});
```

The product must also cancel the session before any in-app navigation that leaves its trusted editor surface. The sample origin is illustrative; use the exact, registered URL for the product.

## Preload registration

Bundle the preload helper and its contract dependencies into each product's preload build. Do not import the main-process host module from the preload.

```js
const { contextBridge, ipcRenderer } = require("electron");
const { exposeDictationBridge } = require("@brightdesk/voice/electron/preload");

exposeDictationBridge({
  contextBridge,
  ipcRenderer,
  approvedLanguageTags: new Set(["en-AU"])
});
```

This is a narrow API: `window.brightdeskDictation`. Do not expose `ipcRenderer` or pass arbitrary channel names to renderer code.

## Local native process adapter

The package also contains `electron/native-engine`, a bounded JSON-lines process adapter for a packaged Rust executable. It launches only an explicit absolute executable path with `shell: false`, uses an allow-listed environment, caps line size and outstanding requests, correlates request IDs, validates V1 events and handles process failure/cancellation. It transports control requests and text/state events, never audio or document content.

The required Rust side is specified by [the V1 native-host JSON-lines protocol](../../docs/NATIVE-HOST-JSONL-PROTOCOL.md). The separate `native-host` Rust executable emits the V1 ready message and lists real CPAL input devices. When the product passes `dictationDirectory`, Start opens the microphone and writes down English with the pinned Moonshine model; without it, Start returns `model-unavailable` and opens nothing. See [Offline dictation](../../README.md).

## Current integration state

- Dictation runs on Linux x64, Apple Silicon macOS and Windows x64. Each was checked in CI with synthetic speech (Brightdesk Voice PR #77). Physical-microphone tests remain with the owner.
- Intel Macs, Windows on ARM and Linux on ARM have no dictation runtime; on those, Start returns `model-unavailable`.
- Both ESM (`.mjs`) and CommonJS (`.cjs`) entry points are provided. All ten current Brightdesk products use CommonJS main/preload entry points, so they should use the `require` exports.

## Backup for a product's own dictation

The ten products keep their own dictation. `@brightdesk/voice/electron/dictation-backup` lets Brightdesk Voice take over when a product's own speech service cannot start:

```js
const { registerBackupDictation } = require("@brightdesk/voice/electron/dictation-backup");

const backup = registerBackupDictation({
  ipcMain,
  resourcesPath: process.resourcesPath,
  isTrustedSender: event => event.sender === mainWindow?.webContents
});
```

It looks for the host and the `dictation` pack that `prepareNativeHost` staged into `resources/native-host`. If either is missing it registers nothing and reports `available: false`. Nothing is launched until the window starts dictation. The backup accepts English only, the language of the pinned model. The product's preload adds `exposeDictationBridge` with `approvedLanguageTags: new Set(["en"])`, and its window calls `window.brightdeskDictation` only after its own service has failed. Call `backup.ownerDestroyed(webContents.id)` when the window closes and `backup.dispose()` before quitting.


## Separate voice-conversion bridge

The package now has a separate draft V1 conversion surface on Brightdesk Voice PR #68:

- `@brightdesk/voice/conversion` — validates an opaque, locally approved model ID, separate input/output device selections, bounded audio-format metadata and ordered lifecycle/metrics events.
- `@brightdesk/voice/electron/conversion-main` — registers fixed conversion-only IPC handlers and binds each session to the trusted originating WebContents. Owner navigation/destruction cancels the session.
- `@brightdesk/voice/electron/conversion-preload` — exposes only `window.brightdeskVoiceConversion` with list/start/stop/cancel/event methods.

Conversion events are metadata only. Do not pass PCM, voice samples, model paths, document contents or native handles through renderer IPC. The main process rechecks every model ID against its admitted local catalogue.

**Current status:** the request/event contract and owner-bound main/preload boundary are implemented on the draft branch. There is not yet a native RVC engine adapter or conversion implementation in the Rust host. No product should expose these methods until the native engine, local model admission, duplex input/output device lifecycle, packaging and end-to-end platform checks are complete. This API is separate from the dictation bridge and does not change `window.brightdeskDictation`.
The bridge commit passed GitHub-hosted validation [#50435944926](https://github.com/conz20/Brightdesk-Voice/actions/runs/50435944926): 186 Node tests, 264 shared Rust tests and 9 native-host tests passed, and formatting, Clippy and the offline native-host release build passed. This does not validate RVC inference, actual capture/render audio or product integration.

## Product-owned transcript insertion lease

The package also exports `TranscriptInsertionSession` from `@brightdesk/voice/insertion`. It binds transcript segments to one product-owned insertion lease, applies provisional updates only at that fixed target, commits final segments, and rolls back unfinished provisional text on Cancel/failure. It stores only segment IDs/revisions—not transcript text or document content—and never chooses or retargets a product editor. Each product must implement the lease callbacks using its own editor/cell/record/task API and undo model. Eight fake-lease tests cover stable target use, revisions, finalization, cancellation, invalid targets and callback failure.

