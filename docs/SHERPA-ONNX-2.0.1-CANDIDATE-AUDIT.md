# Sherpa-ONNX 2.0.1 candidate audit

**Status:** research candidate only. The crate and native libraries have **not** been added to a Brightdesk manifest. No model is approved by this audit.

## Exact source identity

- Rust package: `sherpa-onnx`
- Version: `2.0.1`
- Crates.io release date: 27 October 2026
- Upstream: https://github.com/k2-fsa/sherpa-onnx
- Release: https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1
- Rust API docs: https://docs.rs/sherpa-onnx/2.0.1/sherpa_onnx/
- Package source: https://docs.rs/crate/sherpa-onnx/2.0.1
- Upstream repository licence: Apache-2.0

## Relevant functionality

The safe Rust API exposes:
- `OfflineRecognizer` for utterance/batch speech recognition.
- `OnlineRecognizer` for streaming speech recognition.
- Voice activity detection and spoken-language identification APIs.

The upstream Rust examples include Qwen3 ASR, SenseVoice, and streaming recognizers. This makes the library a plausible adapter target for the provider-neutral Brightdesk ASR contract. It does not establish that every model or language is accurate or distributable.

## Native build and offline-build constraint

Version 2.0.1 links statically by default. Its build script downloads a matching prebuilt native `-lib` archive from the upstream GitHub release unless an archive/library directory is provided.

The documented archive override is:

- `SHERPA_ONNX_ARCHIVE_DIR`: directory holding the exact pre-downloaded archive filename the build script expects.
- `SHERPA_ONNX_LIB_DIR`: directory holding already extracted native libraries.

The version 2.0.1 documentation lists static archives for:
- Linux x86_64 and aarch64.
- macOS x86_64 and arm64.
- Windows x86_64 and arm64.

This automatic build-time download is not acceptable as the Brightdesk release build's default. Before adoption, Brightdesk must retrieve each required archive through a controlled development process, record and verify its SHA-256 hash against upstream release evidence, retain a licensed source copy in an approved build cache, and set the archive/library override so the build is reproducible and offline. No model download or third-party update may occur during ordinary application runtime.

## Direct Rust crate dependencies observed

The docs.rs package metadata lists:
- `serde ^1.0`
- `serde_json ^1.0`
- `sherpa-onnx-sys = 2.0.1`

This is not a complete resolved dependency or native-library bill of materials. Brightdesk still needs an exact locked transitive tree, native ONNX Runtime dependency audit, build-script review, binary hashes, and platform-specific packaging review.

## Licence and model-rights boundary

The upstream Sherpa-ONNX repository declares Apache-2.0. That is evidence about the engine source, not blanket permission for every native binary, optional backend, ONNX Runtime component, model checkpoint, tokenizer, lexicon, or dataset.

For each model, independently review:
- The original checkpoint and export licences.
- Training-data terms and provenance.
- Commercial use and redistribution rights.
- Required notices, attribution, and any non-commercial or share-alike conditions.
- Language-specific limitations and evaluation evidence.

Model rights remain independent from the recognizer library licence. In particular, a Sherpa ONNX example or model export does not grant Brightdesk distribution rights.

## Required work before dependency admission

1. Verify the exact version 2.0.1 source tag and crate checksum.
2. Resolve and review all Rust, native, ONNX Runtime, build, and target-specific dependencies.
3. Inspect build scripts for network, archive extraction, linker, and path behavior.
4. Record SHA-256 hashes for each platform/architecture archive and compare them with the upstream release checksum file.
5. Prove reproducible offline builds for Windows, macOS, and Linux on the pinned Brightdesk toolchain.
6. Verify installer legal notices and native library redistribution rights.
7. Prototype the Rust API behind `brightdesk-voice-asr-api`, starting with a locally available, rights-cleared model.
8. Measure latency, real-time factor, CPU/RAM use, endpointing, and recognition quality on each claimed platform.
9. Verify cancellation, reset, malformed inputs, missing/corrupt model assets, and worker shutdown.
10. Obtain owner approval before adding the dependency to a production Cargo manifest.

## Decision

**Candidate only — not approved.** The API surface and target archive availability are promising, but automatic build-time downloads, the native dependency tree, offline reproducibility, full notices, and model rights remain open. Do not add `sherpa-onnx` to `Cargo.toml` yet.

## Sources

- Rust crate version and dependency metadata: https://docs.rs/crate/sherpa-onnx/2.0.1
- Safe Rust API and static/shared build options: https://docs.rs/sherpa-onnx/2.0.1/sherpa_onnx/
- Upstream release and checksum file: https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1
- Upstream Apache-2.0 licence: https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.1/LICENSE
- Upstream Rust API examples: https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.1/rust-api-examples
