# Brightdesk Voice native host

**Status:** Linux, Windows x64 and macOS Apple Silicon native-host prototypes build successfully. The isolated Moonshine v0.1.6 adapter is unit-tested and integration-tested with a deterministic native C-ABI fixture. The shared capture-buffer → worker → recogniser → transcript/finalise pipeline and cancel cleanup are exercised by tests. The native host is still not wired to start live microphone capture; Start remains fail-closed with `model-unavailable`. This is not a hardware-validated or customer-ready release.

## What it currently does

- Implements the V1 JSON-lines process startup/ready message and a bounded 64 KiB line reader.
- Uses `serde_json` and validates exact request envelopes, request IDs, supported commands, BCP 47 syntax and opaque session/device IDs.
- Implements `listInputDevices` by enumerating the microphone-only CPAL device snapshot and returning bounded device IDs, labels and the system-default flag.
- Rejects a valid Start request with `model-unavailable`. It does not open a microphone stream, create a live `DictationSession`, load a model or emit transcript events.
- Contains an isolated Moonshine Voice v0.1.6 C-API adapter in `src/moonshine.rs`. It uses pinned `libloading 0.9.0`, checks the loaded runtime version against the v3.0.0 header contract, bounds transcript line/text copying, maps streaming revisions to Brightdesk segments and owns stream/transcriber cleanup.
- The loader is crate-private and expects an already-admitted local runtime/model directory. There is currently no signed model pack or production caller.
- Returns `invalid-session` for Stop/Cancel on the native-host protocol because Start currently never opens a session.

## GitHub-hosted verification

The Linux workflow uses Node.js 26.14.0 and Rust/Cargo 1.100.1; it checks the committed lockfile, fetches exact dependencies with `--locked`, runs the Node and Rust suites, compiles and dynamically loads the Moonshine C fixture, runs formatting and warnings-denied Clippy, and builds the native host offline.

- **Linux x64:** [run #50433738756](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738756), commit `cf68af49f9da7483d37b4c747edb4534061f5c57`. 165 Node tests and 284 Rust tests passed. Artifact **17286393904**, archive SHA-256 `9da842edce6f83b61398da9cbe801ce5ca3fde243d814cefd865fcf7c2cc2409`.
- **Windows x64:** [run #50433738762](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738762). 159 Node tests passed, 6 platform-inapplicable Node tests skipped, 264 shared Rust tests and 19 native-host tests passed; warnings-denied Clippy and release build passed. Artifact **17286997759**, archive SHA-256 `b4c6bfeadc9e83a5e22e84f69f7399855879cfc5f44b304d6583fa311372650c`.
- **macOS Apple Silicon arm64:** [run #50433738762](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738762). 165 Node tests and 284 Rust tests passed. This job also builds and loads the native C-ABI fixture and verifies full DictationSession routing. Clippy and the arm64 release build passed. Artifact **17286837750**, archive SHA-256 `31b672d7f34651f2aa8f9b481bf37f549e1759f5220ed3585c6591abc291f1f8`.

All three artifacts expire on 26 December 2026. They are temporary CI evidence, not signed platform releases.

The committed native-host lockfile SHA-256 is:

```text
567a2eec200aef3d2836fb2ee318e008e09704b14b9d14021984f1ea5ff2d209
```

See [native-host CI verification](../docs/NATIVE-HOST-CI-VERIFICATION.md) for coverage and remaining gaps.

## Build

```sh
cargo fetch --manifest-path native-host/Cargo.toml --locked
cargo test --manifest-path native-host/Cargo.toml --locked
cargo build --manifest-path native-host/Cargo.toml --locked --release
```

Use Brightdesk's pinned Rust/Cargo 1.100.1 toolchain. Do not regenerate or hand-edit the committed lockfile; update it only with a deliberate dependency change and successful exact-head CI.

## Integration boundary

The native host currently does not:
- open or capture live microphone samples;
- instantiate a live `DictationSession` from the V1 Start command;
- connect a real CPAL stream to the recogniser;
- load the official Moonshine runtime or model weights;
- emit real partial/final transcripts to an Electron client;
- create a persistent/background recording session; or
- access networks, customer documents or cloud services.

The pinned upstream Moonshine v0.1.6 source identifies English streaming Tiny model files and their integrity metadata, but the runtime and model binaries have not yet been packaged, hashed and admitted by Brightdesk. Signed local admission, full third-party notices, runtime packaging and security review remain open. The candidate is English-only (`en`) and does not yet establish verified en-AU quality.

## Next implementation gates

1. Verify and stage the official v0.1.6 runtime archive and Tiny English streaming model files for each platform; record exact hashes, file notices and redistribution conditions.
2. Add signed local model-pack admission and prevent loading anything outside the application-managed runtime/model directory.
3. Connect the native-host Start/Stop/Cancel protocol to CPAL capture, `DictationSession`, the Moonshine recogniser and typed partial/final transcript events.
4. Run real inference against a licensed speech fixture, then hardware-test microphone permissions, device changes, cancellation, shutdown and offline use on Windows, macOS and Linux.
5. Only then add immutable Brightdesk Voice package dependencies and product-specific insertion adapters to the ten products. Keep all customer dictation controls disabled until product builds and hardware acceptance pass.
