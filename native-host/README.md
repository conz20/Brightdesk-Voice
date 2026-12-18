# Brightdesk Voice native host prototype

**Status:** source prototype only. This crate has not been compiled, tested, packaged or hardware-validated in the current environment. It is not release-ready.

## What it currently does

- Implements the V1 JSON-lines process startup/ready message and a bounded 64 KiB line reader.
- Uses `serde_json` rather than a hand-written JSON parser.
- Validates the exact request envelope, request ID, supported command names, BCP 47 tag syntax, and opaque session/device IDs.
- Implements `listInputDevices` by enumerating the microphone-only CPAL snapshot already provided by `brightdesk-voice-audio`. It returns only bounded device IDs, display labels and the system-default flag.
- Validates that a selected/default input device exists on the fresh enumeration snapshot before handling Start.
- Deliberately returns `model-unavailable` for valid Start requests. It does not open the microphone or create an audio session until a local recognition provider and exact model assets have passed approval.
- Returns `invalid-session` for Stop/Cancel because this prototype cannot yet accept sessions.

## GitHub-hosted verification

A manual workflow is provided at `.github/workflows/native-host-validation.yml`. It:
- requires explicit confirmation that GitHub Actions included compute is available (do not run on paid overage);
- uses Rust/Cargo 1.100.1;
- installs the Linux ALSA development headers;
- generates the native-host Cargo.lock (never hand-edit this file);
- fetches dependencies once, then runs formatting, tests, Clippy and release build with Cargo network access disabled;
- uploads the generated lockfile, Cargo metadata/tree, binary and SHA-256 receipt for seven days.

The workflow is manual-only and has not yet been run for this branch. Until its exact-head run passes and its generated lockfile and dependency evidence are reviewed, this Rust prototype is not build-verified.

## Build

The package is a separate Cargo workspace to avoid changing the currently locked shared library workspace while the native protocol is being reviewed:

```sh
cargo generate-lockfile --manifest-path native-host/Cargo.toml
cargo test --manifest-path native-host/Cargo.toml --locked
cargo build --manifest-path native-host/Cargo.toml --locked --release
```

Use Brightdesk's pinned Rust/Cargo 1.100.1 toolchain. Commit the generated `native-host/Cargo.lock` after reviewing every resolved crate and native dependency licence/security notice. Do not hand-edit the lockfile. The package currently pins `serde_json = 1.0.157`; its direct declared licence is MIT OR Apache-2.0. Its transitive dependency graph remains to be audited.

## Integration boundary

The executable currently supports real local input-device enumeration only. It does not:
- open or capture microphone samples;
- instantiate `DictationSession`;
- run CPAL audio through a recognizer;
- load Sherpa-ONNX or any model;
- emit transcript events;
- create a persistent/background session; or
- access networks, files, documents or cloud services.

Until a model is admitted, the safe behavior for Start is `model-unavailable`, not silent microphone capture.

## Next implementation gates

1. Generate and review the Cargo lockfile and dependency licence/security inventory.
2. Compile, format, test and Clippy-check using Rust 1.100.1.
3. Add session storage and connect explicit device selection to CPAL capture and the existing Rust DictationSession.
4. Admit a local ASR runtime/model only after offline build, hash, licence, native dependency and language-quality review.
5. Implement partial/final event sequencing and real stop/cancel semantics.
6. Test physical microphone permissions, device disappearance, cancellation, shutdown, privacy and offline operation on Windows, macOS and Linux.
