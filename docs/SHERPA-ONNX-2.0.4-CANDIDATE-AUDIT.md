# Sherpa-ONNX 2.0.4 runtime and native-library candidate audit

**Reviewed:** 18 December 2026  
**Status:** current Rust ASR runtime candidate; **not admitted**. No Sherpa dependency, native archive or model weights have been added to the Brightdesk-Voice workspace.  
**Exact upstream tag:** `v2.0.4` — commit `4d40f91e0ddedf4bc7937aee5a2ca5862785a745`.

## Decision summary

Move the current Rust ASR runtime candidate from v2.0.3 to **Sherpa-ONNX 2.0.4** for further evaluation. This is a research/version decision only, not dependency admission.

Two changes in the v2.0.4 release are relevant to Brightdesk:

1. **Windows ARM64 static-link compatibility:** upstream PR #4453 changes the Windows ARM64 release build to MSVC 14.44 (v143) and adds a Rust link test using the actual static archive. Brightdesk still needs its own exact target/toolchain build and packaged-load evidence.
2. **Streaming punctuation preservation:** upstream PR #4454 adds the per-stream `keep_leading_punct` option so a streaming recognizer can retain leading punctuation after endpoint reset. Brightdesk must test this on the selected model and its segment joiner before using it.

The release does not establish model rights, accuracy, en-AU performance, Brightdesk packaging compatibility or native microphone acceptance.

## Exact upstream package and API

- Rust wrapper crate: `sherpa-onnx = 2.0.4`, Apache-2.0.
- FFI/sys crate: `sherpa-onnx-sys = 2.0.4`, Apache-2.0; the wrapper pins the sys crate to the matching version.
- The wrapper defaults to static linkage. Shared linkage is an explicit feature choice.
- The safe Rust wrapper provides `OfflineRecognizer` / `OfflineStream` and `OnlineRecognizer` / `OnlineStream` APIs. These must remain internal to the Voice provider implementation; product crates consume only the Brightdesk provider-neutral recognition contract.
- The native sys build declares archive-extraction and download dependencies, including `bzip2`, `tar`, `ureq` and `zip`. The exact resolved versions and their licences have not been admitted by this review.

## Build-time network boundary

The sys build script supports `SHERPA_ONNX_LIB_DIR` and `SHERPA_ONNX_ARCHIVE_DIR`. When a matching pre-provisioned native archive is not supplied, the build script can call `ureq` to download a release archive.

**`CARGO_NET_OFFLINE=true` alone does not block this build-script download path.** Brightdesk must not rely on Cargo's offline flag as the only network control.

Before admission:

1. Pin the wrapper and sys crates to exact version 2.0.4.
2. Review the exact source, all Rust/build dependencies and all platform-specific/native libraries.
3. Select each native archive from the immutable v2.0.4 release and independently calculate SHA-256 from downloaded bytes.
4. Inventory the archive contents, native dynamic dependencies, build scripts, copyright notices, licences and redistribution obligations.
5. Set `SHERPA_ONNX_LIB_DIR` or `SHERPA_ONNX_ARCHIVE_DIR` to the verified local inputs.
6. Use a fresh isolated Cargo target directory and block outbound network for the complete build.
7. Generate Cargo.lock with Brightdesk's pinned Rust 1.100.1 toolchain. Never hand-edit the lockfile.
8. Test the selected linkage mode in the actual Windows, macOS and Linux application packages.

Static and shared linkage both remain candidates. Choose only after measuring package footprint, load behavior, signing, update/uninstall handling and dependency notices on the actual packaged products.

## Model/runtime separation

Sherpa-ONNX is an inference runtime, not a speech model. Its Apache-2.0 library licence does not grant rights to model weights, tokenizers, training data, conversion scripts or model-specific assets.

The existing Pages prototype references the separate **Moonshine Tiny English** model archive. Its exact asset names, sizes and digest declarations are recorded in [Moonshine Tiny English model candidate review](MOONSHINE-TINY-EN-MODEL-CANDIDATE-REVIEW.md). That model is a possible English utterance baseline only; it is not a multilingual or streaming model, and its en-AU quality is not yet verified.

A separate native streaming model must be evaluated for live partial results. Do not describe repeated offline decoding, VAD chunking or utterance processing as native streaming.

## Remaining admission gates

- [ ] Generate a Brightdesk Cargo lockfile for exact Sherpa-ONNX 2.0.4 using Rust 1.100.1 after the runtime dependency is approved for an isolated prototype.
- [ ] Review all resolved Rust/build/target dependencies and RustSec advisories.
- [ ] Independently hash and inventory the selected v2.0.4 native archives.
- [ ] Complete native SBOM, licence/NOTICE and redistribution review.
- [ ] Prove a network-blocked build from pre-provisioned, verified inputs.
- [ ] Select and separately approve an exact model package, model weights, tokenizer, conversion chain and training-data terms.
- [ ] Implement the provider inside `brightdesk-voice-core` behind an opt-in feature; do not expose Sherpa types to product crates.
- [ ] Test offline and online recognizer lifecycle, resource bounds, cancellation, transcript ordering, punctuation and error mapping.
- [ ] Verify offline microphone-to-transcript behavior and model quality on Windows, macOS and Linux.
- [ ] Verify language-specific accuracy with licensed evaluation material and fluent-speaker review.

No Sherpa dependency, native archive, model pack, production recognizer or customer-ready dictation capability is approved by this audit.

## Sources

- [Sherpa-ONNX v2.0.4 release](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4)
- [Exact v2.0.4 source commit](https://github.com/k2-fsa/sherpa-onnx/commit/4d40f91e0ddedf4bc7937aee5a2ca5862785a745)
- [Windows ARM64 static-link fix, PR #4453](https://github.com/k2-fsa/sherpa-onnx/pull/4453)
- [Streaming punctuation option, PR #4454](https://github.com/k2-fsa/sherpa-onnx/pull/4454)
- [Rust wrapper manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/Cargo.toml)
- [Rust sys manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx-sys/Cargo.toml)
- [Rust sys build script](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx-sys/build.rs)
- [Rust offline recognition API](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/src/offline_asr.rs)
- [Rust online recognition API](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs)
