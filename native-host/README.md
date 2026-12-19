# Brightdesk Voice native host

**Status:** Linux native-host prototype with an isolated Moonshine v0.1.6 streaming adapter candidate. The adapter compiles and passes its unit tests, but it is not connected to microphone capture or the V1 Start command. Start remains fail-closed with `model-unavailable`. This is not a hardware-validated or cross-platform release.

## What it currently does

- Implements the V1 JSON-lines process startup/ready message and a bounded 64 KiB line reader.
- Uses `serde_json` and validates exact request envelopes, request IDs, supported commands, BCP 47 syntax and opaque session/device IDs.
- Implements `listInputDevices` by enumerating the microphone-only CPAL device snapshot and returning bounded device IDs, labels and the system-default flag.
- Rejects a valid Start request with `model-unavailable`. It does not open a microphone stream, create a `DictationSession`, load a model or emit transcript events.
- Contains an isolated Moonshine Voice v0.1.6 C-API adapter in `src/moonshine.rs`. It uses the pinned `libloading 0.9.0` crate, checks the loaded runtime version against the v3.0.0 header contract, bounds transcript line/text copying, maps streaming line revisions to Brightdesk segments and owns stream/transcriber cleanup.
- Keeps that adapter unreachable from Start. The loader is crate-private and expects an already-admitted local runtime and model directory; there is currently no signed model pack or production caller.
- Returns `invalid-session` for Stop/Cancel because no session can currently be started.

## GitHub-hosted verification

The workflow at `.github/workflows/native-host-validation.yml`:
- uses Node.js 26.14.0 and Rust/Cargo 1.100.1;
- checks the committed `native-host/Cargo.lock` and fetches exact dependency sources with `--locked`;
- runs both Cargo formatting checks, the shared Voice Rust workspace tests, native-host tests and warnings-denied Clippy;
- builds the Linux native-host executable in release mode with Cargo network access disabled;
- uploads Cargo metadata/tree, the binary and SHA-256 receipt.

**Latest exact-head verification:** [run #50431607588](https://github.com/conz20/Brightdesk-Voice/actions/runs/50431257526) passed all steps for commit `8702d15c1d94206321a2405a967722e5a88a79d6`. It passed 165 Node tests, 264 shared Rust tests and 19 native-host tests (283 Rust tests total), both formatting checks, Clippy with warnings denied, locked dependency fetches and the offline Linux release build.

The committed lockfile SHA-256 is:

```text
567a2eec200aef3d2836fb2ee318e008e09704b14b9d14021984f1ea5ff2d209
```

The matching CI artifact is **17285804389**, named `brightdesk-voice-native-host-3c02aaa2543f735652559651f14f9d4357fcb5bc`, with archive SHA-256:

```text
b26f67dc20fa0586b38aeff5c76b617f125245e4321a30a850a85fc36cfca682
```

The build receipt records Linux executable SHA-256 `7ad308b4c297e7fae524e5c6d3e55bee30ea95a646fede8505961fb59d2c9fee`. The artifact expires on 26 December 2026. It is CI evidence, not a signed cross-platform release. See [native-host CI verification](../docs/NATIVE-HOST-CI-VERIFICATION.md).

## Build

The native host is a separate Cargo workspace:

```sh
cargo fetch --manifest-path native-host/Cargo.toml --locked
cargo test --manifest-path native-host/Cargo.toml --locked
cargo build --manifest-path native-host/Cargo.toml --locked --release
```

Use Brightdesk's pinned Rust/Cargo 1.100.1 toolchain. Do not regenerate or hand-edit the committed lockfile; update it only with a deliberate dependency change and a successful exact-head CI run.

## Integration boundary

The native host currently does not:
- open or capture microphone samples;
- instantiate `DictationSession`;
- connect CPAL capture to a recognizer;
- load the Moonshine runtime or weights;
- produce partial/final transcripts;
- create a persistent/background recording session; or
- access networks, customer documents or cloud services.

The Moonshine research manifest currently declares zero artifacts and has no detached signature or trusted signing-key ID. Runtime and model artifacts, hash verification and signed admission, complete redistribution notices, security review and platform packaging remain open. The candidate is English-only (`en`) and does not yet establish verified en-AU quality.

## Next implementation gates

1. Complete runtime/model provenance, licence, native dependency and security review; obtain real runtime/model artifacts with verified hashes and signed local admission.
2. Connect the native host to the existing CPAL capture and `DictationSession` lifecycle without sending raw PCM through renderer IPC.
3. Implement and test real partial/final transcript events, selected-device revalidation, Stop, Cancel, device-loss and shutdown semantics.
4. Hardware-test microphone permissions, device changes, cancellation and offline operation on Windows, macOS and Linux.
5. Only then add immutable Brightdesk Voice package dependencies and product-specific insertion adapters to the ten products. Keep customer dictation controls disabled until their product builds and hardware acceptance pass.
