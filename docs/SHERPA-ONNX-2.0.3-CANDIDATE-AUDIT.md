# Historical Sherpa-ONNX 2.0.3 runtime and native-library audit

**Superseded:** 11 December 2026. Sherpa-ONNX 2.0.4 is now the current Rust runtime candidate for continued evaluation. Keep this page as the exact v2.0.3 research record only; use [the v2.0.4 candidate audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md) and [v2.0.4 integration design](SHERPA-ONNX-2.0.4-RUST-ASR-INTEGRATION-DESIGN.md) for current implementation decisions.

**Review date:** 3 December 2026  
**Status:** source and release-metadata review completed; dependency admission, native redistribution, offline build, and model approval remain blocked.  
**Repository:** `conz20/Brightdesk-Voice`

## Decision

This document records the former Sherpa-ONNX 2.0.3 candidate. It is no longer the current runtime direction; use v2.0.4 for new evaluation and integration work. **Do not add either version to the Brightdesk Cargo workspace or customer installers until the current v2.0.4 admission gates pass.** This audit reviews source manifests, the Rust API surface, the build script, and official release asset metadata. It does not add a dependency, download or independently hash the native archives, complete a Cargo.lock, run an offline build, approve a model, or prove microphone-to-transcript operation.

The 2.0.1 audit, integration sketch, archive manifest, and verifier remain useful historical records only. They are not authoritative for 2.0.3.

## Exact upstream identity

- Rust wrapper crate: `sherpa-onnx = 2.0.3`.
- FFI crate: `sherpa-onnx-sys = 2.0.3`; the wrapper pins this dependency to exactly `=2.0.3`.
- Upstream release: [v2.0.3](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.3), published 22 November 2026.
- Tag commit: `38016c6e0622e90bf417c35e8b47e0eb805af417`.
- Both Rust manifests declare Apache-2.0. This declaration applies to those Rust packages; it does not establish the licences of the native libraries inside a release archive or any model weights.

The Rust wrapper and FFI source reviewed for this note are pinned to the v2.0.3 tag, not the moving upstream default branch.

**Implementation handover:** use the companion [Sherpa-ONNX 2.0.3 Rust ASR integration design](SHERPA-ONNX-2.0.3-RUST-ASR-INTEGRATION-DESIGN.md) for the mapping to Brightdesk's provider-neutral contract, streaming/offline lifecycle, resource bounds and acceptance tests. This audit remains the source for exact dependency, API and native-build findings.

## Rust package and API review

The wrapper manifest declares:

- Edition 2021 and package version 2.0.3.
- Exact `sherpa-onnx-sys = 2.0.3` dependency.
- `serde` with derive support and `serde_json`.
- Default feature `static`; optional `shared` feature.

The sys manifest declares these build dependencies:

- `bzip2 = 0.4`
- `tar = 0.4`
- `ureq = 2.12` with proxy-from-environment support
- `zip = 9`

These are manifest ranges, not a resolved Brightdesk dependency tree. No 2.0.3 lockfile, RustSec review, native SBOM, or full notice review has been produced.

### API changes relevant to dictation

The v2.0.3 Rust `OfflineRecognizerResult` exposes `lang` and `lang_probs` for Whisper results. The source documents `lang_probs` as empty unless the stream's `top_k_langs` option is set. This is useful result metadata, not proof of general language detection, support for all Whisper languages, or recognition quality. It must not silently override an explicit user language selection.

The Rust API still distinguishes native streaming through `OnlineRecognizer` from utterance/offline recognition through `OfflineRecognizer`. Brightdesk must advertise streaming only for an exact model/runtime combination that has passed streaming acceptance. VAD plus repeated decoding through an offline recognizer remains simulated interim output, not native online streaming.

Keep the existing Brightdesk `LocalRecognizer` / `LocalRecognitionSession` contract as the boundary. Product crates must not depend directly on Sherpa types, and the recognizer must not own microphone capture, UI, or transcript insertion.

## Native build behavior and offline-build risk

The v2.0.3 wrapper defaults to static linking. The sys build script supports static or shared linking and chooses a target-specific native archive.

The build script has three important behaviors:

1. `SHERPA_ONNX_LIB_DIR` takes precedence and points directly to a pre-extracted native-library directory. The script checks only that this path is a directory; it does not verify the identity, contents, or SHA-256 of the files inside it.
2. `SHERPA_ONNX_ARCHIVE_DIR` points to a pre-provisioned directory containing the exact archive filename for the target and linkage mode. When the expected archive is missing from this directory and the build cache is empty, the script returns an error.
3. If neither local override supplies the native input, the build script uses `ureq` to download the archive from the versioned GitHub release. This is build-time network activity and is not acceptable as an uncontrolled Brightdesk build side effect.

There is an additional cache condition: the script checks its `target_dir/sherpa-onnx-prebuilt` cache before consulting `SHERPA_ONNX_ARCHIVE_DIR`. If an archive is already cached, it may reuse that file without checking the supplied archive directory. Use a fresh, isolated `CARGO_TARGET_DIR` for the first admitted build, or independently verify the cached archive as well.

The build script does not hash the archive or inventory the extracted files. `CARGO_NET_OFFLINE=true` alone is not a sufficient network control because the fallback uses `ureq` rather than Cargo's registry downloader. The build environment must block outbound network access independently.

### Required controlled build sequence

1. Acquire the exact release archive through a controlled Brightdesk engineering intake process.
2. Independently SHA-256 the downloaded bytes and compare them with the reviewed release asset digest below.
3. Store the verified file in a read-only, controlled archive directory; retain source URL, byte size, digest, retrieval record, and approval.
4. Start with a clean isolated Cargo target directory and set `SHERPA_ONNX_ARCHIVE_DIR` to the verified archive directory.
5. Block outbound network access for the entire dependency build and compilation. A missing or incorrect archive must fail closed.
6. Inventory extracted native files, symlinks, dynamic dependencies, licences, notices, and hashes. The upstream build script does not perform this Brightdesk review.
7. Generate the lockfile with the approved Brightdesk toolchain. Do not hand-write or infer Cargo.lock entries.
8. Repeat the build and native-load test on each supported target, then prove the packaged app works with the network disabled.

Do not use `SHERPA_ONNX_LIB_DIR` as a shortcut around archive verification. If it is used after extraction, verify the extracted directory against a recorded file inventory first.

## Official native archive candidates

The following names match the target/linkage mapping in the v2.0.3 Rust sys build script. Digests are GitHub Releases API asset digest metadata. They are reference values only: Brightdesk has not downloaded these bytes or independently recalculated their hashes.

### Static archives — wrapper default

| Rust target | Exact release asset | Bytes | GitHub asset SHA-256 |
|---|---|---:|---|
| `x86_64-unknown-linux-gnu` | `sherpa-onnx-v2.0.3-linux-x64-static-lib.tar.bz2` | 24,301,893 | `f927e695d29b8c7ea3fda97eed215204b210fd57f9faf990a93377bac098ad57` |
| `aarch64-unknown-linux-gnu` | `sherpa-onnx-v2.0.3-linux-aarch64-static-lib.tar.bz2` | 22,735,595 | `11f9860fd4dc18af397a493ee9bcb88d18c6ba1b235fb3041ec1a3ef6522364b` |
| `x86_64-apple-darwin` | `sherpa-onnx-v2.0.3-osx-x64-static-lib.tar.bz2` | 21,611,475 | `aa2669f175bc3b496788308e211e1bbb792ca7ba654f79db69bf20bef1d597a0` |
| `aarch64-apple-darwin` | `sherpa-onnx-v2.0.3-osx-arm64-static-lib.tar.bz2` | 22,092,534 | `c86468ad8f79b679550f0865cc1a67747f58b8cc8780623ed7d8367fd4b541a3` |
| `x86_64-pc-windows-msvc` | `sherpa-onnx-v2.0.3-win-x64-static-MT-Release-lib.tar.bz2` | 127,590,743 | `2dfaeacf899e8d21584caab54a55933b481b5dccbb3615e92daecc6f0618e781` |
| `aarch64-pc-windows-msvc` | `sherpa-onnx-v2.0.3-win-arm64-static-MT-Release-lib.tar.bz2` | 151,255,089 | `5496543fcb89da9cfadb7115669d55677adc35e5e823e0858de2af826e74768c` |

### Shared archives — explicit alternative

| Rust target | Exact release asset | Bytes | GitHub asset SHA-256 |
|---|---|---:|---|
| `x86_64-unknown-linux-gnu` | `sherpa-onnx-v2.0.3-linux-x64-shared-lib.tar.bz2` | 10,072,252 | `898e710a00ae0ed64e82d8696f65e40969e18c65e664b41fa80c52c4d865bd33` |
| `aarch64-unknown-linux-gnu` | `sherpa-onnx-v2.0.3-linux-aarch64-shared-cpu-lib.tar.bz2` | 12,796,603 | `e67c22b1d06a20cd5e1577d14be2d80d9be7cf555dc0732b9af3dbc37843a5dc` |
| `x86_64-apple-darwin` | `sherpa-onnx-v2.0.3-osx-x64-shared-lib.tar.bz2` | 10,281,635 | `eb9aaf3fcad6d81d38425356dacaaddc507516c8f8b222128d0f473c5199ca2a` |
| `aarch64-apple-darwin` | `sherpa-onnx-v2.0.3-osx-arm64-shared-lib.tar.bz2` | 8,997,173 | `632ea83f617d9995f01a889cc61f19579e64b0964f67e84a3526a94a049d0c70` |
| `x86_64-pc-windows-msvc` | `sherpa-onnx-v2.0.3-win-x64-shared-MT-Release-lib.tar.bz2` | 8,551,938 | `61a0b0371b54554c65068f994c83de482e78928fa9d0b7dfb7c35a451595e7fb` |
| `aarch64-pc-windows-msvc` | `sherpa-onnx-v2.0.3-win-arm64-shared-MT-Release-lib.tar.bz2` | 8,128,614 | `5c6067347a1e9a48bda537e450f3ea6f7156e6d48b661cae730c4acd912ad09f` |

The shared archive inputs are smaller in this release, especially on Windows. They also carry dynamic-library loading and packaging responsibilities: the build script copies runtime libraries for Windows and sets runtime search paths/copies Unix libraries for shared builds. **Prototype shared linkage first as the smaller archive candidate, but do not select it for production until Windows/macOS/Linux load, signing, installer, update, and uninstall tests pass.** Archive size alone does not determine final installed size or licensing obligations.

The build script's static link list includes Sherpa, Kaldi/FST, ONNX Runtime, sentencepiece, utf8proc and other native components. Every extracted component and notice remains in scope for the Brightdesk SBOM and redistribution review.

## Model and language boundary

A runtime version does not approve a speech model. Keep the separate evaluation order:

1. Nemotron 3.5 streaming ASR as a streaming candidate.
2. Qwen3-ASR-0.6B int8 as a broader offline candidate.
3. Multilingual Whisper as a comparison baseline; Whisper `tiny.en` remains English-only.

These are research candidates, not model-pack approvals or language-support claims. Model weights, tokenizers, conversion/export scripts, training-data rights, exact files, digests, language coverage, hardware needs, and recognition quality must be reviewed independently. Brightdesk currently has no verified or usable-with-limitations language support claim.

## Platform choice

Keep capture and recognition as separate layers. CPAL 0.18.2 is the current microphone/device candidate, with WASAPI on Windows, CoreAudio on macOS, and ALSA on Linux. The v2.0.3 release supplies matching library archives for the six common x64/AArch64 desktop target triples listed above; those release assets are not hardware-test evidence.

Do not make Windows system speech APIs a required production recognizer for the first cross-platform release. The older `Windows.Media.SpeechRecognition` API requires MSIX package identity, while Microsoft's newer Windows AI Speech Recognition API is still marked experimental. A single local runtime keeps model, language, offline, and transcript behavior more consistent across the three desktop platforms.

## Remaining admission gates

- [ ] Pin wrapper and sys crates to the reviewed version, generate Cargo.lock with the approved toolchain, and review the full direct/transitive/build dependency graph.
- [ ] Decide static versus shared linkage after a packaged prototype; shared is the first candidate to test, not a final decision.
- [ ] Download only the exact six target archives required for the supported platform matrix; independently hash every archive and compare the bytes.
- [x] Add a separate twelve-record static/shared v2.0.3 metadata manifest and version-specific verifier with regression tests. The upstream digest values remain metadata-only until Brightdesk independently hashes downloaded bytes; see [the v2.0.3 verification guide](SHERPA-ONNX-2.0.3-NATIVE-ARCHIVE-VERIFICATION.md). The v2.0.1 verifier remains separate and unchanged.
- [ ] Review every native library, dynamic dependency, licence, attribution, NOTICE, and redistribution obligation in the selected archives.
- [ ] Run dependency and native-binary security checks; preserve exact versions, hashes, source URLs, and tool versions.
- [ ] Prove an offline build using a clean target directory, pre-provisioned verified archives, and outbound network blocked.
- [ ] Build and load-test Windows x64/ARM64, macOS x64/ARM64, and Linux x64/AArch64 as actually packaged.
- [ ] Validate one model end to end, including rights, exact files, offline load, cancellation, memory bounds, transcript correctness, and measured quality.
- [ ] Keep model resources disabled until their manifest, signature, compatibility, provenance, and licence checks pass.

## Brightdesk evidence boundary

The Brightdesk Cargo workspace still contains only its existing audio and core crates; Sherpa 2.0.3 has not been added and no native archives or model weights have been committed. The historical verifier and manifest remain tied to v2.0.1 shared libraries. A separate v2.0.3 manifest now contains twelve static/shared GitHub release metadata records, and a version-specific local verifier plus 20 regression tests are present. No 2.0.3 archive has been downloaded or independently hashed; the manifest digests remain upstream metadata. PR #42 carries the CPAL adapter separately and remains uncompiled. No successful local recognizer, physical microphone-to-transcript path, platform hardware pass, or customer release is claimed by this audit.

## Sources

- [Sherpa-ONNX v2.0.3 release and assets](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.3)
- [Exact v2.0.3 tag commit](https://github.com/k2-fsa/sherpa-onnx/commit/38016c6e0622e90bf417c35e8b47e0eb805af417)
- [Rust wrapper Cargo manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/rust/sherpa-onnx/Cargo.toml)
- [Rust sys Cargo manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/rust/sherpa-onnx-sys/Cargo.toml)
- [Rust sys build script](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/rust/sherpa-onnx-sys/build.rs)
- [Rust offline recognizer API](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/rust/sherpa-onnx/src/offline_asr.rs)
- [Rust online recognizer API](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs)
- [Rust crate README](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.3/sherpa-onnx/rust/sherpa-onnx/README.md)
- [CPAL releases](https://github.com/RustAudio/cpal/releases)
- [Windows desktop speech recognition requirements](https://learn.microsoft.com/en-us/windows/apps/develop/input/speech-recognition)
- [Windows AI speech recognition status and package requirements](https://learn.microsoft.com/en-us/windows/ai/apis/speech-recognition)
