# Sherpa-ONNX 2.0.4 runtime and native-library candidate audit

**Status:** current Rust ASR candidate for continued evaluation. **Not admitted.** This audit pins the v2.0.4 source and release record. It does not add a dependency, download archives, create a Cargo.lock entry, approve model weights, or prove microphone-to-transcript operation.

## Decision summary

Move the current candidate from v2.0.3 to **Sherpa-ONNX 2.0.4**. The upgrade is justified by two directly relevant changes:

1. **Windows ARM64 static link compatibility:** upstream [PR #4453](https://github.com/k2-fsa/sherpa-onnx/pull/4453) changes the Windows ARM64 release build to MSVC 14.44 (v143) and adds a Rust test that extracts the actual static archive, links a program referencing the offline recognizer and runs it. The v2.0.3 crate README documents that its original Windows ARM64 static archive requires MSVC 14.52; MSVC 14.44 and 14.51 can fail with unresolved `__std_*` STL helper symbols.
2. **Streaming punctuation preservation:** upstream [PR #4454](https://github.com/k2-fsa/sherpa-onnx/pull/4454) adds `keep_leading_punct` as a per-stream option. Setting it to `1` keeps leading punctuation in streaming results after endpoint reset; the default behavior is unchanged and the setting survives `Reset()`. The v2.0.4 Rust `OnlineStream` wrapper exposes `set_option(&str, &str)`, so Brightdesk can configure this without writing custom FFI.

These are relevant improvements, not evidence that Brightdesk's Windows ARM64 build or punctuation behavior has passed. Both still require Brightdesk-side tests.

## Exact upstream identity

- Release: [Sherpa-ONNX v2.0.4](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4), published 9 December 2026.
- Exact tag commit: `4d40f91e0ddedf4bc7937aee5a2ca5862785a745`.
- Wrapper crate: `sherpa-onnx = 2.0.4`, edition 2021, `Apache-2.0`.
- FFI crate: `sherpa-onnx-sys = 2.0.4`, edition 2021, `Apache-2.0`; the wrapper pins it exactly to `=2.0.4`.
- Wrapper defaults to the `static` feature. `shared` is an explicit alternative.
- Wrapper runtime dependencies: `serde`, `serde_json`.
- Sys build dependencies include `bzip2 0.4`, `tar 0.4`, `ureq 2.12` (proxy-from-env), and `zip 9`. These are declared ranges, not the resolved Brightdesk dependency graph.

The exact source references are pinned to the immutable v2.0.4 tag below. Do not rely on docs.rs pages labelled `latest` as immutable API evidence.

## Rust API and Brightdesk mapping

The wrapper offers RAII-owned safe Rust types for offline and streaming recognition. The backend must remain private inside `brightdesk-voice-core`; products should see only Brightdesk's provider-neutral contract and must never receive Sherpa C/FFI types.

- **Offline:** `OfflineRecognizer` and `OfflineStream` accept waveform input and decode when the utterance is ready. This is final-result recognition; it must not be described as live streaming.
- **Streaming:** `OnlineRecognizer` and `OnlineStream` support chunked waveform input, readiness/decode loops, endpoint checks, reset and final-input handling. Model-specific capability must be tested independently.
- **Punctuation:** `OnlineStream::set_option("keep_leading_punct", "1")` may be used when Brightdesk's segment joiner requires leading punctuation after endpoint resets. Set this explicitly on each new stream and verify that reset preserves it. Do not change the default for all callers without a tested Brightdesk policy.
- **String safety:** the safe wrapper creates C strings with `CString::new(...).unwrap()`; Brightdesk should use fixed, compile-time option keys and values rather than pass untrusted text through generic option setters.
- **Language metadata:** Whisper `OfflineRecognizerResult` exposes `lang` and `lang_probs` as metadata. `lang_probs` depends on the stream's `top_k_langs` option. It is not proof of language support, language-detection quality, or a reason to override the user's selected language.
- **Resource bounds:** bound total utterance duration/sample memory and worker lifetime. A bounded input chunk does not bound a stream that can accumulate indefinitely. Cancellation and endpoint reset must release resources.

The presence of an API does not prove that a candidate model uses it correctly, supports Australian English, or meets Brightdesk latency/accuracy requirements.

## Native archives and linkage

The separate [v2.0.4 archive manifest](../data/sherpa-onnx-2.0.4-native-archives.json) contains the twelve official GitHub release metadata records for static and shared libraries across Linux x64/AArch64, macOS x64/arm64 and Windows x64/arm64. The [version-specific verifier](../scripts/verify-sherpa-onnx-2.0.4-native-archive.mjs) and [intake guide](SHERPA-ONNX-2.0.4-NATIVE-ARCHIVE-VERIFICATION.md) are separate from the historical v2.0.3 tooling.

The SHA-256 values currently in the manifest are GitHub Releases API asset digests. Brightdesk has not independently recalculated them from downloaded bytes. No archive has been extracted, inventoried or admitted.

Shared archives are materially smaller than the static release archives, particularly Windows ARM64. This makes shared linkage worth prototyping first, not an automatic production choice. The sys build script copies required DLLs on Windows and adds runtime paths/copies shared libraries on Unix-like platforms; packaged loading, signing, installer, update and uninstall behavior must be tested on each OS.

## Build and offline policy

The sys build script supports `SHERPA_ONNX_LIB_DIR` and `SHERPA_ONNX_ARCHIVE_DIR`. If the expected archive is not provisioned, it can call `ureq` directly to download from GitHub Releases. `CARGO_NET_OFFLINE=true` alone does not prevent that build-script network fallback.

Before admitting this dependency:

1. Review the exact wrapper/sys source and the full resolved Rust, build and native dependency graph.
2. Download only the selected target archives through controlled intake; independently hash them and compare the bytes with the recorded release metadata.
3. Inventory every extracted native library, symlink, dynamic dependency and notice. Complete security, attribution, licence and redistribution review.
4. Use a fresh isolated `CARGO_TARGET_DIR`, point to the verified pre-provisioned archive directory, and block outbound network for the complete build.
5. Generate Cargo.lock with Brightdesk's pinned Rust 1.100.1 toolchain; never hand-edit it.
6. Prove Windows x64/ARM64, macOS x64/arm64 and Linux x64/AArch64 builds and runtime loading as actually packaged.

## Remaining admission gates

- [ ] Resolve and review all Rust/build dependencies; generate a real Cargo.lock entry only after approval.
- [ ] Independently download/hash and inventory selected v2.0.4 native archives.
- [ ] Complete native SBOM, licence/NOTICE, security and redistribution review.
- [ ] Prototype and choose static/shared linkage based on real packaged load tests and footprint.
- [ ] Reproduce the MSVC 14.44 Windows ARM64 static-link check with Brightdesk's pinned Rust toolchain.
- [ ] Implement the private provider within `brightdesk-voice-core` and test online/offline lifecycles, cancellation, limits, errors and transcript contract.
- [ ] Test `keep_leading_punct` after endpoint reset and segment joining.
- [ ] Admit a model only after its licence, provenance, files, supported languages, quality and offline resource bounds are independently verified.
- [ ] Complete end-to-end microphone-to-transcript testing on all supported platforms.

No customer-ready dictation, production runtime dependency, approved model or platform support claim is made by this audit.

## Sources

- [v2.0.4 release](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4)
- [Exact v2.0.4 tag commit](https://github.com/k2-fsa/sherpa-onnx/commit/4d40f91e0ddedf4bc7937aee5a2ca5862785a745)
- [Windows ARM64 static-link fix and test, PR #4453](https://github.com/k2-fsa/sherpa-onnx/pull/4453)
- [Per-stream leading-punctuation option, PR #4454](https://github.com/k2-fsa/sherpa-onnx/pull/4454)
- [v2.0.4 Rust wrapper manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/Cargo.toml)
- [v2.0.4 Rust sys manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx-sys/Cargo.toml)
- [v2.0.4 Rust sys build script](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx-sys/build.rs)
- [v2.0.4 Rust online recognition API](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs)
- [v2.0.4 Rust offline recognition API](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/src/offline_asr.rs)
- [v2.0.4 Rust crate README](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/README.md)
