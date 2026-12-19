# Native-host CI verification and dependency evidence

**Scope:** exact-head Linux build/test evidence for the shared Brightdesk Voice adapters, the isolated Moonshine streaming adapter candidate and the Rust native-host prototype. This does not prove physical microphone capture, actual Moonshine model inference or cross-platform release readiness.

## Latest exact-head validation

The latest fully successful locked workflow is [GitHub Actions run #50432125439](https://github.com/conz20/Brightdesk-Voice/actions/runs/50432125439), for commit `51721edbe3084d6a37d5b8bd279321fd443f5b4d` on PR #66's branch.

The workflow used Node.js **26.14.0** and Rust/Cargo **1.100.1** on GitHub-hosted Ubuntu. Every step succeeded:

1. Brightdesk language and model-pack validators, including the Moonshine candidate schema.
2. Node.js tests: **165 passed, 0 failed**.
3. Verify the committed native-host Cargo lockfile and fetch exact dependency sources with `--locked`.
4. Fetch all locked shared-workspace target dependencies.
5. Formatting checks for both Cargo workspaces.
6. Shared Rust workspace tests: **264 passed, 0 failed**.
7. Native-host tests: **20 passed, 0 failed**.
8. Compile the pinned Moonshine C-ABI fixture using warnings-as-errors.
9. Clippy for both workspaces with warnings denied.
10. Offline Linux release build of `brightdesk-voice-native-host`.
11. Capture dependency metadata/tree and SHA-256 checksums; upload the evidence artifact.

The run passed **284 Rust tests** in total (264 shared + 20 native-host) and 165 Node tests.

The new C-ABI integration test dynamically loads the compiled fixture through `libloading`, validates the expected C function symbols/version, submits a PCM block, observes a partial transcript then the final revision with the same line ID, and checks stream/transcriber cleanup happens exactly once. It tests Brightdesk's adapter call path and ABI layout using a deterministic fixture; it is not an inference run against Moonshine's actual runtime or model.

## Committed lockfile and build artifact

The separate native-host dependency lockfile is committed at `native-host/Cargo.lock`. Its SHA-256 is:

```text
567a2eec200aef3d2836fb2ee318e008e09704b14b9d14021984f1ea5ff2d209
```

CI does not run `cargo generate-lockfile`. It verifies the committed file is present, fetches exact locked dependencies with `cargo fetch --locked`, and uses `--locked` for tests, Clippy, metadata and the release build.

GitHub uploaded artifact **17286646623**, named `brightdesk-voice-native-host-95b1d2a5263775a72dbe90fe975982017e4ab78b`. Its archive SHA-256 is:

```text
b2112ee7a328c2fa169c3fcd848b99779d386a25fc24c312f3f7f1d2f06632e1
```

The artifact contains the 870-line lockfile, Cargo metadata/tree, Linux release executable and its checksum receipt. The artifact expires on **26 December 2026**. It is temporary CI evidence, not a signed cross-platform release.

## Dependency metadata review

The generated Cargo metadata contains **92 packages**: three Brightdesk workspace packages and 89 registry packages. All 92 packages have a non-empty declared licence expression. The declared expressions are permissive families (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense and Unicode-3.0 combinations); the metadata contains no GPL, LGPL or AGPL expression. The direct native-host dependencies include `libloading 0.9.0` (ISC) and `serde_json 1.0.157` (MIT OR Apache-2.0); CPAL is pinned at 0.18.2 (Apache-2.0) in the shared audio workspace.

This is metadata screening, not legal clearance. It does **not** verify the exact licence text shipped by every crate, copyright/notice obligations, security advisories, model redistribution terms or target-specific native system-library requirements. Linux ALSA development headers were installed on the runner. macOS and Windows native dependencies still need separate build, notice and packaging reviews.

Do not treat this record as a completed SBOM, security audit, complete third-party notice set or model redistribution approval.

## What this proves

Verified for the exact commit above on GitHub-hosted Linux:

- The CommonJS/ESM package exports, TypeScript declarations, Electron main/preload bridge, trusted-origin and main-frame checks, owner navigation/destruction cancellation, event sequencing, bounded transcript tracking and product insertion lease tests pass.
- The Moonshine candidate manifest and schema validator pass without treating the candidate as an admitted or installed model.
- The isolated Moonshine adapter compiles; tests cover model-directory layouts, missing assets, bounded transcript copying, timestamp mapping, Brightdesk segment revisions, runtime-version compatibility and malformed transcript buffers.
- The native C-ABI fixture exercises dynamic symbol resolution, library version check, native stream creation, PCM submission, partial/final transcript mapping and exactly-once resource cleanup.
- Rust formatting, 264 shared Rust tests, 20 native-host tests and Clippy pass.
- The native-host executable compiles in release mode using the committed lockfile after dependencies have been fetched; the build itself has Cargo network access disabled.
- The lockfile and archive hashes are recorded in the artifact.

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
