# Brightdesk Voice package and ten-product consumption

**Status:** the shared JavaScript/Electron bridge is merged in [PR #61](https://github.com/conz20/Brightdesk-Voice/pull/61). The Moonshine adapter candidate, native C-ABI fixture and committed Cargo lockfile are in draft [PR #66](https://github.com/conz20/Brightdesk-Voice/pull/66). Linux, Windows x64 and macOS Apple Silicon native-host workflows passed on commit `cf68af49f9da7483d37b4c747edb4534061f5c57`. No consumer product repository has yet been changed to depend on the shared package.

## Package contract

The root package is named `@brightdesk/voice` and exposes:
- `@brightdesk/voice` — provider-neutral V1 request/event validation.
- `@brightdesk/voice/channels` — fixed V1 Electron channel names.
- `@brightdesk/voice/electron/main` — trusted Electron main-process session adapter.
- `@brightdesk/voice/electron/preload` — narrow `contextBridge` adapter.
- `@brightdesk/voice/electron/native-engine` — bounded process adapter for the packaged native executable.
- `@brightdesk/voice/insertion` — product-owned insertion lease and transcript update contract.

Each JavaScript export offers ESM and CommonJS entry points. Product renderers should consume only `window.brightdeskDictation`; renderer code must not import the main-process or native implementation.

## Stable dependency pin

Do not add a Git dependency on draft PR #66 to product `package.json` files. Wait until the native host is release-ready, the runtime/model admission and release checks are complete, and the adapter is merged/tagged. Then install by immutable commit SHA or signed release tag, never by a moving branch name.

Example after the stable revision has been approved:

```json
{
  "dependencies": {
    "@brightdesk/voice": "git+https://github.com/conz20/Brightdesk-Voice.git#<approved-immutable-commit>"
  }
}
```

The placeholder must be replaced with the reviewed merged commit or release tag. Regenerate each product's package lockfile with its pinned Node.js 26.14.0 toolchain and retain the exact resolved commit.

## Product wiring pattern

Each product's trusted Electron main process should:
1. Resolve its own packaged absolute native-host executable path.
2. Create an engine adapter with `createNativeVoiceEngineAdapter({ executablePath })`.
3. Register `registerDictationIpcHost` with the product's exact `BrowserWindow.webContents` identity and exact trusted application URL.
4. Call `ownerDestroyed(webContents.id)` when the owner window is destroyed and `ownerNavigated(webContents.id)` when its main frame leaves the trusted editor document; call `dispose()` during app shutdown.

Each product's preload should expose only the narrow `window.brightdeskDictation` interface with a locally approved language allow-list. Each product then owns its editor insertion adapter. The shared engine never receives editor contents, selected cells, record/task data, DOM nodes, selection offsets or product-private identifiers.

## Current release boundary

The package is not ready for product dependencies:
- The native host can enumerate input devices, but Start returns `model-unavailable`.
- PR #66 adds an isolated Moonshine Voice v0.1.6 streaming adapter candidate. It checks the loaded runtime version, validates streaming model directory files, and is compiled/unit-tested. Linux/macOS CI exercises the native C-ABI fixture and the full DictationSession capture-buffer/worker/recogniser pipeline. Windows x64 and macOS arm64 release builds pass.
- No official runtime binary or model weights are included or loaded yet. Signed local asset admission, per-file SHA-256, archive notices, security review, and actual speech-inference checks remain open.
- Linux, Windows and macOS verification passes against the pinned Node 26.14.0 and Rust 1.100.1 toolchains. The native-host lockfile is committed and fetched with `--locked`.
- No product repository currently consumes this package.
- Pages and Sheets still contain their older separate dictation prototypes; the other eight product repositories do not yet have this shared adapter wired in.

Keep product adapters and customer dictation controls disabled until the native host actually captures and transcribes locally and packaged acceptance tests pass.
