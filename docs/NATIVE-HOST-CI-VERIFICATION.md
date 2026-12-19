# Native-host CI verification and dependency evidence

**Scope:** exact-head Linux build/test evidence for the shared Brightdesk Voice adapters, the isolated Moonshine streaming adapter candidate and the Rust native-host prototype. This does not prove physical microphone capture, model inference or cross-platform release readiness.

## Latest exact-head validation

The latest fully successful locked workflow is [GitHub Actions run #50430882187](https://github.com/conz20/Brightdesk-Voice/actions/runs/50430882187), for commit `c83beeb7b378fd657b6cfcaf593550e8527e0d61` on PR #66's branch.

The workflow used Node.js **26.14.0** and Rust/Cargo **1.100.1** on GitHub-hosted Ubuntu. Every step succeeded:

1. Brightdesk language and model-pack validators, including the Moonshine candidate schema.
2. Node.js tests: **165 passed, 0 failed**.
3. Verify the committed native-host Cargo lockfile and fetch its exact dependencies with `--locked`.
4. Fetch all locked shared-workspace target dependencies.
5. Formatting checks for both Cargo workspaces.
6. Shared Rust workspace tests: **264 passed, 0 failed**.
7. Native-host tests: **15 passed, 0 failed**.
8. Clippy for both workspaces with warnings denied.
9. Offline Linux release build of `brightdesk-voice-native-host`.
10. Capture dependency metadata/tree and SHA-256 checksums; upload the evidence artifact.

The run passed **279 Rust tests** in total (264 shared + 15 native-host) and 165 Node tests.

## Committed lockfile and build artifact

The separate native-host dependency lockfile is committed at `native-host/Cargo.lock`. Its SHA-256 is:

```text
567a2eec200aef3d2836fb2ee318e008e09704b14b9d14021984f1ea5ff2d209
```

CI no longer runs `cargo generate-lockfile`. It verifies the committed file is present, fetches the exact locked dependencies with `cargo fetch --locked`, and uses `--locked` for tests, Clippy, metadata and the release build.

GitHub uploaded artifact **17286051156**, named `brightdesk-voice-native-host-8a89f5441f5ff9a8c8ee27af9ed02c68eb49760f`. Its ZIP SHA-256 is:

```text
cda6cb771f4dd1352072212fcf26568e36b84bc4150bef7f12a75e161705cec8
```

The artifact contains the 870-line lockfile, Cargo metadata/tree, Linux release executable and its checksum receipt. The receipt records:

- `native-host/Cargo.lock`: `567a2eec200aef3d2836fb2ee318e008e09704b14b9d14021984f1ea5ff2d209`
- Linux release executable: `7ad308b4c297e7fae524e5c6d3e55bee30ea95a646fede8505961fb59d2c9fee`

The artifact expires on **26 December 2026**. It is temporary CI evidence, not a signed cross-platform release.

## Dependency metadata review

The generated Cargo metadata contains **92 packages**: three Brightdesk workspace packages and 89 registry packages. All 92 packages have a non-empty declared licence expression. The direct native-host dependencies include `libloading 0.9.0` and `serde_json 1.0.157`; CPAL is pinned at 0.18.2 in the shared audio workspace.

This is a metadata completeness check only. It does **not** verify the exact licence text shipped by every crate, copyright/notice obligations, security advisories, model redistribution terms or target-specific native system-library requirements. Linux ALSA development headers were installed on the runner. macOS and Windows native dependencies still need separate build, notice and packaging reviews.

Do not treat this record as a completed SBOM, security audit, complete third-party notice set or model redistribution approval.

## What this proves

Verified for the exact commit above on GitHub-hosted Linux:

- The CommonJS/ESM package exports, TypeScript declarations, Electron main/preload bridge, trusted-origin and main-frame checks, owner navigation/destruction cancellation, event sequencing, bounded transcript tracking and product insertion lease tests pass.
- The Moonshine candidate manifest and schema validator pass without treating the candidate as an admitted or installed model.
- The isolated Moonshine adapter compiles; its tests for required model-file layouts, missing assets, bounded transcript copying, timestamp mapping and Brightdesk segment revisions pass.
- Rust formatting, 264 shared Rust tests, 15 native-host tests and Clippy pass.
- The native-host executable compiles in release mode using the committed lockfile after dependencies have been fetched; the build itself has Cargo network access disabled.
- The lockfile hash and Linux binary hash are recorded in the CI artifact.

## What is not implemented or verified

- Physical microphone capture, permission prompts, opening a CPAL stream or routing live samples into the recognizer.
- A running `DictationSession` in the native host.
- A signed, approved Moonshine model pack or bundled native runtime library; the candidate manifest still declares **zero model artifacts and zero bytes**.
- Real Moonshine inference, recognition accuracy, punctuation, streaming latency or language quality. The adapter is not wired into the native host's Start command.
- en-AU recognition quality; the candidate declares only upstream-claimed `en`, not Brightdesk-verified Australian English.
- Hardware acceptance on Linux, macOS or Windows.
- macOS/Windows compilation, packaging, signing, installation, upgrade/uninstall or runtime dependency checks.
- Product repository dependencies or any of the ten product editor insertion adapters.
- Complete third-party source licence text, native library notices, vulnerability review or model redistribution approval.

The native executable deliberately returns `model-unavailable` for a valid Start request. It does not open the microphone while no locally admitted recognizer/model is installed.

## Follow-up gates

1. Complete runtime/model provenance, licence, native dependency and security review; obtain the signed local runtime/model assets and verify their exact hashes.
2. Connect explicit device selection to CPAL capture and the existing Rust dictation-session lifecycle.
3. Implement and test real partial/final transcript events, selected-device revalidation, stop/cancel and device-loss semantics.
4. Run physical microphone and packaging acceptance on Windows, macOS and Linux before any product exposes microphone controls.
5. Only after the shared engine is release-ready, add immutable dependency pins and individual editor insertion adapters to the ten product repositories.
