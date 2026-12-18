# Brightdesk Voice package and ten-product consumption

**Status:** package entry points are prepared in the current native-host review branch. No consumer product has been changed to depend on this unmerged branch.

## Package contract

The repository root package is now named `@brightdesk/voice` and exposes:
- `@brightdesk/voice` — provider-neutral V1 request/event validation.
- `@brightdesk/voice/channels` — fixed V1 Electron channel names.
- `@brightdesk/voice/electron/main` — trusted Electron main-process session adapter.
- `@brightdesk/voice/electron/preload` — narrow `contextBridge` adapter.
- `@brightdesk/voice/electron/native-engine` — bounded process adapter for the packaged native executable.

Each export offers ESM and CommonJS entry points. All ten current Brightdesk product repositories use CommonJS Electron main/preload entry points, so they should use `require()` from the main/preload layers. Product renderers should consume only the public `window.brightdeskDictation` interface and never import the main/native implementation.

## Stable dependency pin

Do not add a Git dependency on this draft branch to product `package.json` files. Wait until the shared implementation is merged, reviewed and assigned a stable commit/tag. Then install by immutable commit SHA or signed release tag, never by a moving branch name.

Example after the stable revision has been approved:

```json
{
  "dependencies": {
    "@brightdesk/voice": "git+https://github.com/conz20/Brightdesk-Voice.git#<approved-immutable-commit>"
  }
}
```

The placeholder must be replaced with the reviewed merged commit or release tag. Regenerate each product's package lockfile with its pinned Node.js 26.14.0 toolchain and retain the exact commit resolved by npm.

## Product wiring pattern

Each product's trusted Electron main process:
1. Creates its own packaged absolute native-host executable path.
2. Creates an engine adapter with `createNativeVoiceEngineAdapter({ executablePath })`.
3. Registers `registerDictationIpcHost` with the product's exact `BrowserWindow.webContents` identity and exact trusted application URL.
4. Cancels the session when the owner window is destroyed or navigates away; calls `dispose()` during application shutdown.

Each product's preload:
1. Imports `exposeDictationBridge` via CommonJS.
2. Supplies the locally approved language allow-list.
3. Exposes the one narrow `window.brightdeskDictation` bridge only.

Each product then owns an editor-target adapter. The shared engine never receives editor contents, selected cells, record data, task data, DOM nodes, selection offsets or product-private identifiers.

## Current release boundary

The package is not ready for a product dependency yet:
- The native host prototype can enumerate input devices, but Start returns `model-unavailable`.
- There is no admitted offline ASR runtime/model or microphone-to-transcript implementation.
- The native-host Cargo.lock/build and exact-head validation are pending.
- No product repository currently consumes this package.
- Pages and Sheets still contain their older separate dictation prototypes.

Keep the product adapters unexposed/disabled until the native host actually captures and transcribes locally and its packaged acceptance tests pass.
