# Brightdesk Voice native host prototype

**Status:** Linux source prototype; exact-head Linux compilation, tests, formatting, Clippy and offline release build passed at commit `f02d5fa51bfaeea7265363105696084d59257275` in [GitHub-hosted run #50393623428](https://github.com/conz20/Brightdesk-Voice/actions/runs/50393623428). Node checks included 158 tests, the shared Rust workspace passed 255 tests and the native host passed nine tests. It has not been hardware-validated or cross-platform packaged and is not release-ready.

## What it currently does

- Implements the V1 JSON-lines process startup/ready message and a bounded 64 KiB line reader.
- Uses `serde_json` rather than a hand-written JSON parser.
- Validates the exact request envelope, request ID, supported command names, BCP 47 tag syntax, and opaque session/device IDs.
- Implements `listInputDevices` by enumerating the microphone-only CPAL snapshot already provided by `brightdesk-voice-audio`. It returns only bounded device IDs, display labels and the system-default flag.
- Validates the Start request's BCP 47 syntax and device-choice shape only. It does not currently re-enumerate/resolve the selected device in the Start path because Start is refused before capture; a future capture implementation must validate against a fresh device snapshot.
- Deliberately returns `model-unavailable` for valid Start requests. It does not open the microphone or create an audio session until a local recognition provider and exact model assets have passed approval.
- Returns `invalid-session` for Stop/Cancel because this prototype cannot yet accept sessions.

## GitHub-hosted verification

The workflow at `.github/workflows/native-host-validation.yml` runs on the native-host integration branch and matching pull requests. It:
- uses Rust/Cargo 1.100.1 and Node.js 26.14.0;
- installs the Linux ALSA development headers;
- generates the separate native-host Cargo.lock (never hand-edit it);
- fetches dependencies once, then runs formatting, tests, Clippy and release build with Cargo network access disabled;
- uploads the generated lockfile, Cargo metadata/tree, binary and SHA-256 receipt for seven days.

**Current exact-head verification:** run [#50393623428](https://github.com/conz20/Brightdesk-Voice/actions/runs/50393623428) passed all steps for commit `f02d5fa51bfaeea7265363105696084d59257275`: 158 Node tests, 255 shared Rust tests, nine native-host tests, formatting, Clippy with warnings denied and offline release build. The generated Cargo.lock is retained in the CI artifact rather than committed to this branch. CI generates it per run, so dependency resolution is not yet frozen across builds. See [native-host CI verification](../docs/NATIVE-HOST-CI-VERIFICATION.md).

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

1. Commit the generated Cargo.lock from the validated CI artifact, switch CI to locked fetch/build without re-resolving, and complete the source-level licence/notice/security inventory.
2. Compile, format, test and Clippy-check using Rust 1.100.1.
3. Add session storage and connect explicit device selection to CPAL capture and the existing Rust DictationSession.
4. Admit a local ASR runtime/model only after offline build, hash, licence, native dependency and language-quality review.
5. Implement partial/final event sequencing and real stop/cancel semantics.
6. Test physical microphone permissions, device disappearance, cancellation, shutdown, privacy and offline operation on Windows, macOS and Linux.
