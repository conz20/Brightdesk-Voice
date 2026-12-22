# Brightdesk Voice adapter guide

How the ten Brightdesk apps and Brightdesk Suite use the one shared Voice engine.

## Architecture

```text
App window (buttons, status)              each app
  | preload bridge, fixed IPC channels
App main process: createVoiceManagerHost  packages/bridge-contract
  | createNativeVoiceEngineAdapter        packages/bridge-contract/native-engine.cjs
  | JSON lines over stdin/stdout, protocol V1
brightdesk-voice-native-host              native-host (Rust)
  | pinned vocal-fast-rs CPU runtime + oneDNN
Microphone and speakers
```

| Layer | Owns |
| --- | --- |
| App | Where the Voice button is, and passing its main window to `createVoiceManagerHost` |
| Trusted main process | Which window may use Voice, model approval, microphone permission, process lifecycle |
| Native host | Devices, models, conversion, releasing audio |

Audio, file paths and model contents never cross into an app window.

## Adapter API

Version: `adapterVersion` 1, protocol 1. Every request and reply is checked for exact fields.

| Call | Result |
| --- | --- |
| `getCapabilities()` | Platform, architecture, and whether conversion, dictation and hardware acceleration are available |
| `listInputDevices()`, `listOutputDevices()` | Device ID, label, whether it is the system default |
| `listLocalModels()` | Compatible local models, with an ID derived from the file contents |
| `approveLocalModel()`, `revokeLocalModel()` | Records or removes the licence and voice-permission confirmation |
| `armMicrophone()` | Asks macOS for microphone permission |
| `start()`, `stop()`, `cancel()` | Runs one conversion session |
| `onEvent()` | `started`, `metrics`, `degraded`, then exactly one of `stopped`, `cancelled` or `failed` |

Only one session can run in an app at a time. `failed` always carries one of the codes in
`VOICE_CONVERSION_ERROR_CODES`.

### Lifecycle rules

- The engine starts on the first request, not when the app opens.
- If the engine crashes or stops answering, the active session fails once and the next request
  starts a replacement. The replacement waits until the old process has exited.
- If a device is lost, the engine closes both audio devices first and then reports
  `device-disappeared`. Glitches and automatic rerouting do not end a session.
- `dispose()` is permanent. Closing the Voice window or quitting the app calls it.

### Electron details that matter

- The top-level frame is the one whose `parent` is `null`. `senderFrame` has no `isMainFrame`
  property, so a check on it refuses every request.
- Electron drops `error.code` when an IPC handler throws, and when an error crosses
  `contextBridge`. The preload bridges recover the code from the message.

## Adding Voice to an app

```js
const { createVoiceManagerHost } = require("@brightdesk/voice/electron/voice-manager");

const voice = createVoiceManagerHost({
  electron: require("electron"),
  productName: "Brightdesk Pages",
  getMainWindow: () => mainWindow
});
app.on("before-quit", () => { void voice.dispose(); });
```

1. Pin `@brightdesk/voice` to a full commit. All apps and Suite must use the same one.
2. In the preload, invoke `brightdesk:voice-conversion:open-manager` from a button.
3. In electron-builder `beforePack`, call `prepareNativeHost` from `@brightdesk/voice/prepare-native-host`.
4. Add `{ from: "release/voice-native-host", to: "native-host", filter: ["**/*"] }` to `extraResources`.
5. Set `NSMicrophoneUsageDescription` for macOS.

The packaged engine is in `resources/native-host` on Windows and Linux, and in
`<App>.app/Contents/Resources/native-host` on macOS.

## Platforms

| Platform | Status |
| --- | --- |
| Windows x64 | Built and started in CI |
| macOS Apple Silicon and Intel | Built as one universal program; CI starts it on Apple Silicon only |
| Linux x64 | Built and started in CI |
| Linux ARM64, Windows ARM64 | Not supported. The packaging script refuses to build them |

Processing uses the CPU only. Signed macOS builds also need the
`com.apple.security.device.audio-input` entitlement.

## Models

- Formats: `.vfr` and `.vfrm` packages that contain the voice, HuBERT and RMVPE parts. Incomplete or
  unreadable files are not listed.
- Limits: 64 models listed, 8 GB per file.
- Nothing is bundled or downloaded. Users import their own files, then confirm the licence and the
  source voice's permission. A changed file gets a new ID and needs approval again.

## Offline and online

Everything above works without a connection, and the engine makes no network requests. Voice has no
online features. The product offline-first contract does not allow voice-model downloads, so adding one
would need the owner to change that contract first.

## Build and test

```bash
node --test
cargo test --workspace --all-features --locked
cargo test --manifest-path native-host/Cargo.toml --features rvc-cpu
```

The `rvc-cpu` feature needs the pinned oneDNN SDK in `VOCAL_CPU_ONEDNN_ROOT`. To test the adapter
against a staged engine:

```bash
BRIGHTDESK_VOICE_NATIVE_HOST=/path/to/brightdesk-voice-native-host \
  node --test tests/voice-native-host-integration.test.cjs
```

### What has been tested

| Check | Covers | Runs on |
| --- | --- | --- |
| `scripts/check-real-engine.cjs` | The real engine loads a model and converts a tone | Windows, macOS, Linux |
| `scripts/check-virtual-audio.sh` | A full Start and Stop session through virtual devices | Linux |
| `scripts/check-installed-product.cjs` | Installs the product, opens Voice, lists and approves a model, closes, and uninstalls | Windows, Linux, macOS |
| The same check with a virtual microphone and speaker | Start and Stop inside the installed product | Linux |

The installed-product check covers the Suite and all ten products, using each one's newest installer
built from `main`. On macOS an Apple Silicon Mac and an Intel Mac each check the ten products in turn
with `scripts/check-installed-on-mac.sh`, because hosted Macs are scarce on the free plan. The Suite is left
out there: its macOS download holds all eleven installers, about 14 GB, more than a hosted Mac has room for. The model in all of these checks is made of random numbers. They show that
the engine runs, not how a voice sounds.

### What has not been tested

- A real voice with a licensed model, including its quality and delay
- Physical microphones and speakers, unplugging them, and permission prompts
- The Suite installed on macOS, signed macOS builds, and any Intel Mac

These need a person and a physical computer on each platform.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Every request fails with `invalid-session` | The request must come from the top-level frame of the app's main window |
| `capture-failed` as soon as Voice opens | The engine file or its oneDNN library is missing from `native-host` |
| No default device on Linux | `XDG_RUNTIME_DIR` must be set, so ALSA can reach PipeWire or PulseAudio |
| `model-unavailable` | The model is not approved, has changed since approval, or is incomplete |
| `device-disappeared` | Reconnect the device, refresh the list and start again |
