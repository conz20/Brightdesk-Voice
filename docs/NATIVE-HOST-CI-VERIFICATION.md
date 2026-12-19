# Native-host CI verification and dependency evidence

**Scope:** exact-head Linux, Windows x64 and macOS Apple Silicon build/test evidence for the shared Brightdesk Voice adapters, isolated Moonshine streaming adapter candidate and Rust native-host prototype. This does not prove physical microphone capture, inference against real Moonshine model weights or customer release readiness.

## Linux validation

[Run #50433738756](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738756) passed for commit `cf68af49f9da7483d37b4c747edb4534061f5c57` using Node.js **26.14.0** and Rust/Cargo **1.100.1**:

- Node.js: **165 passed, 0 failed**.
- Shared Rust workspace: **264 passed**.
- Native host: **20 passed**.
- Both formatting checks, committed-lock verification, locked dependency fetch, C-ABI fixture compilation/loading, warnings-denied Clippy, offline Linux release build and artifact upload succeeded.

Linux artifact **17286393904** (`brightdesk-voice-native-host-cc3f7ed44298afbce6e589a47ed03910af34c554`) has archive SHA-256:

```text
9da842edce6f83b61398da9cbe801ce5ca3fde243d814cefd865fcf7c2cc2409
```

## Windows x64 and macOS Apple Silicon validation

[Cross-platform run #50433738762](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738762) passed both jobs for the same code commit.

| Check | Windows x64 | macOS Apple Silicon arm64 |
|---|---:|---:|
| Node tests | 159 passed, 6 skipped, 0 failed | 165 passed, 0 failed |
| Shared Rust tests | 264 passed | 264 passed |
| Native-host tests | 19 passed | 20 passed |
| Cargo formatting | Passed | Passed |
| Warnings-denied Clippy | Passed | Passed |
| Release executable build | Passed | Passed |
| Moonshine C-ABI fixture | Not enabled on Windows yet | Passed |

The Windows C-ABI fixture is Unix-gated because the current native fixture build step uses the platform C compiler on Linux/macOS. Windows still compiles the adapter, runs all portable native-host tests, runs Clippy and builds the x64 executable. Windows fixture/DLL loading remains a useful follow-up check.

Artifacts from run #50433738762:

- Windows x64 artifact **17286997759**, archive SHA-256 `b4c6bfeadc9e83a5e22e84f69f7399855879cfc5f44b304d6583fa311372650c`.
- macOS arm64 artifact **17286837750**, archive SHA-256 `31b672d7f34651f2aa8f9b481bf37f549e1759f5220ed3585c6591abc291f1f8`.

All three platform artifacts expire **26 December 2026**. They are temporary CI evidence, not signed installers or release packages.

## What the C-ABI and pipeline tests prove

The native C fixture is compiled with warnings-as-errors on Linux and macOS. Rust loads it via `libloading`, validates symbol/version contract, creates a native stream, submits a bounded 16 kHz mono f32 PCM block, receives partial then final transcript revisions for the same provider line, and releases the stream/transcriber exactly once.

The same deterministic fixture exercises the repository's existing `DictationSession` pipeline: bounded SPSC capture buffer → resampling worker → recogniser adapter → partial transcript → finish/final transcript. Active Cancel is also verified to close the capture worker and recogniser stream.

These tests prove the adapter's FFI call path and pipeline contract with a deterministic fixture. They are not inference against Moonshine's actual runtime/model, a microphone hardware test or an end-to-end native-host protocol test.

## Committed lockfile and build evidence

The native-host dependency lockfile is committed at `native-host/Cargo.lock`. Its SHA-256 is:

```text
567a2eec200aef3d2836fb2ee318e008e09704b14b9d14021984f1ea5ff2d209
```

CI no longer regenerates it. CI verifies the committed file, fetches exact dependencies with `cargo fetch --locked`, and uses `--locked` for tests, Clippy and release builds.

## Dependency metadata screening

The generated Cargo metadata contains **92 packages**: three Brightdesk workspace packages and 89 registry packages. All 92 packages have declared licence expressions. The declared crate expressions are permissive families (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense and Unicode-3.0 combinations); this metadata check does not verify the complete text and notices shipped with the runtime archives or all transitive target-native system libraries.

The Moonshine v0.1.6 upstream LICENSE states the code outside `core/third-party` is MIT and that every streaming STT model is MIT. This identifies the model family licence; it does not substitute for checking the runtime archive's included third-party notices and the precise terms for distributing the bundled files. Upstream source: [Moonshine v0.1.6 licence](https://github.com/moonshine-ai/moonshine/blob/d8d8fa29d05ca67441a7719e70099f9f48917a93/LICENSE).

## What is not implemented or verified

- Live microphone capture or opening a CPAL input stream from the native-host Start command.
- Native-host Start/Stop/Cancel session wiring and real protocol transcript events.
- Download/staging of the official runtime archives and actual model weights into Brightdesk packaging.
- Signed local model-pack admission, exact SHA-256 per model file, or trusted asset-root enforcement.
- Inference using Moonshine's real runtime/model, speech accuracy, punctuation, latency or en-AU language quality.
- Windows loading through a real native C fixture DLL; the Windows adapter build and portable tests pass, but fixture loading is not enabled there.
- Physical microphone acceptance or packaged offline tests on any hardware.
- Product repository dependencies or any of the ten product editor insertion adapters.
- Complete third-party notices, runtime archive security review, vulnerability review or signed installers/uninstallers/upgrades.

The native host intentionally returns `model-unavailable` for a valid Start request. It does not open the microphone while there is no locally admitted runtime/model.

## Follow-up gates

1. Verify and stage the official Moonshine v0.1.6 native runtime archives for Linux x64, Windows x64 and macOS arm64; inspect all bundled libraries and notices.
2. Stage the English Tiny Streaming model pinned by v0.1.6, verify sizes/checksums and MIT notices, and implement signed local admission.
3. Connect native-host Start/Stop/Cancel to explicit device selection, CPAL capture, `DictationSession`, Moonshine inference and typed partial/final events.
4. Exercise real inference against a redistributable speech sample and run physical microphone/permission/device-loss/offline tests on all three OSes.
5. Only after the shared engine is release-ready, add immutable dependency pins and product-specific insertion adapters to the ten Brightdesk product repositories.
