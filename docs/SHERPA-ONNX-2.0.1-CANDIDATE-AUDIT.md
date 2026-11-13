# Sherpa-ONNX 2.0.1 runtime and native-library audit

**Review date:** 13 November 2026  
**Status:** owner-approved engineering direction; native packaging and dependency admission remain evidence-gated. This audit does not add the crate or native binaries to Brightdesk.

## Exact source identity

- Rust wrapper: \`sherpa-onnx = 2.0.1\`
- FFI/sys crate: \`sherpa-onnx-sys = 2.0.1\`
- Upstream: https://github.com/k2-fsa/sherpa-onnx
- Release: https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1
- Tag commit: \`af2d8d81dbfa61c4cea4c568da78f3982edca005\`
- Wrapper manifest: https://github.com/k2-fsa/sherpa-onnx/blob/af2d8d81dbfa61c4cea4c568da78f3982edca005/sherpa-onnx/rust/sherpa-onnx/Cargo.toml
- Sys manifest: https://github.com/k2-fsa/sherpa-onnx/blob/af2d8d81dbfa61c4cea4c568da78f3982edca005/sherpa-onnx/rust/sherpa-onnx-sys/Cargo.toml
- Sys build script: https://github.com/k2-fsa/sherpa-onnx/blob/af2d8d81dbfa61c4cea4c568da78f3982edca005/sherpa-onnx/rust/sherpa-onnx-sys/build.rs
- Upstream source licence: Apache-2.0.

The Rust API provides offline and online recognizer interfaces. That makes it a reasonable runtime candidate for both phrase-based transcription and streaming dictation, but does not approve every model or its weights.

## Rust and native build footprint

The v2.0.1 wrapper declares:

- \`sherpa-onnx-sys = 2.0.1\`
- \`serde = 1.0\` with derive support
- \`serde_json = 1.0\`

The sys crate declares build dependencies:

- \`bzip2 = 0.4\`
- \`tar = 0.4\`
- \`ureq = 2.12\` with proxy-from-environment support
- \`zip = 9\`

These are declared version ranges, not a resolved lockfile. Generate and review the full Cargo.lock for Brightdesk's pinned Rust 1.99.1 toolchain before adoption. Include build dependencies, target-specific dependencies, native runtime components, and every bundled notice in the software bill of materials.

The wrapper defaults to the \`static\` feature. Its supported feature selection is \`static\` or \`shared\`; enabling both is rejected. A shared build has runtime-library and packaging responsibilities. A static build has different archive size, linker, and redistribution implications. Choose only after a working Windows, macOS, and Linux prototype has compared both modes.

## Build-script network behaviour — important

The upstream build script can download a version-matched native archive from GitHub when it cannot use an existing library directory or pre-provisioned archive. It uses \`ureq\` for that fallback. A normal \`cargo build\` is therefore not automatically an offline build.

The upstream script exposes two controls:

- \`SHERPA_ONNX_ARCHIVE_DIR\`: points to a directory containing the exact archive filename expected for the build target and selected linkage mode. The script copies and extracts the supplied archive.
- \`SHERPA_ONNX_LIB_DIR\`: points directly to a pre-extracted native-library directory and bypasses archive acquisition/extraction.

The build script does **not** perform Brightdesk's required SHA-256 allow-list check on these locally supplied files. Brightdesk must verify each archive before it reaches either directory. \`SHERPA_ONNX_LIB_DIR\` only checks that the path is a directory; it does not prove the files inside are the correct release.

**Required Brightdesk build rule:** pre-provision an allow-listed archive, verify its SHA-256 against the reviewed release record, pass \`SHERPA_ONNX_ARCHIVE_DIR\` (or a controlled extracted \`SHERPA_ONNX_LIB_DIR\`), and block build-time outbound network access. If the archive is missing or has the wrong name, the build must fail rather than fall back to an unreviewed download. Ordinary application runtime must never fetch the native library or model from a third-party host.

## Version 2.0.1 shared-library archive candidates

The following are exact assets listed by the upstream v2.0.1 GitHub release. They are smaller shared-library archive candidates, not a selected linkage decision and not yet approved for redistribution. SHA-256 values below are the release API's published asset digests. The Brightdesk intake process must still hash the downloaded bytes independently and record the result.

| Target | Exact release asset | Size (bytes) | Published SHA-256 |
|---|---|---:|---|
| Windows x64 (MSVC, MT Release) | \`sherpa-onnx-v2.0.1-win-x64-shared-MT-Release-lib.tar.bz2\` | 7,899,712 | \`afa4de3ca4ab0afd53bb4aab40d28ee15608364b549ffc0fe0caf6489bfc39a5\` |
| Windows ARM64 (MSVC, MT Release) | \`sherpa-onnx-v2.0.1-win-arm64-shared-MT-Release-lib.tar.bz2\` | 7,578,353 | \`dafeaf85cb74b2142413052a52b5b8d33f34c68c64bf919f5fde60ec1104e1cf\` |
| macOS x64 | \`sherpa-onnx-v2.0.1-osx-x64-shared-lib.tar.bz2\` | 9,956,644 | \`be9042971c5d1b14da76a960534d2a8cdb6f0e5e02f5e1dc8bddff8576359bdd\` |
| macOS ARM64 | \`sherpa-onnx-v2.0.1-osx-arm64-shared-lib.tar.bz2\` | 8,730,600 | \`e2d57ad9c83803d6c48f259caa66e44879bd4c4724c61f0d51a277b411bffb1d\` |
| Linux x64 | \`sherpa-onnx-v2.0.1-linux-x64-shared-lib.tar.bz2\` | 9,710,131 | \`532c45bbd41036d83cd70606797529aa8086c2053395a58967736c727625b120\` |
| Linux AArch64 (CPU) | \`sherpa-onnx-v2.0.1-linux-aarch64-shared-cpu-lib.tar.bz2\` | 12,500,491 | \`15bd737eae467da32ec97e3740a329a535fd21e33caca4f327b0081451d11533\` |

Release assets and their hashes are published at https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1. The release also contains other builds (including static variants, GPU-specific variants, and different Windows CRT configurations). Do not substitute another file just because the name looks similar. The correct Windows CRT variant and the static/shared strategy need a target build and packaging proof.

These rows cover common desktop architectures only. They do not establish support for every CPU, operating-system version, libc, Windows runtime, or distribution.

## Licence and redistribution review still required

The Rust wrapper and sys crate declare Apache-2.0. This does not by itself prove the licence and redistribution rights for:

- ONNX Runtime and all other native libraries inside the release archive.
- The exact binaries selected for each platform and architecture.
- Third-party notices, copyright statements, and any additional licence texts in those archives.
- The resolved Rust and native build dependency trees.
- Any model checkpoint, tokenizer, vocabulary, or training dataset.

Before packaging, extract each selected archive in a controlled review workspace, inventory every file, identify the origin and licence of each native component, preserve upstream notices, and produce Brightdesk installer legal notices. The release API digest is useful integrity evidence but is not a licence grant or security review.

## Required admission gates

1. Generate a committed lockfile with exact transitive versions for the pinned Rust 1.99.1 toolchain.
2. Review source identity, package checksums, build scripts, and every direct/transitive/build dependency.
3. Independently hash the selected native release archive and compare it with the published digest above.
4. Inventory the extracted native binaries and their licences/notices, including ONNX Runtime and codecs or tokenizers.
5. Check current RustSec and upstream advisories for Rust and native dependencies.
6. Prove an offline build with network access blocked and the native archive pre-provisioned.
7. Prove application startup, model loading, cancellation, release of native resources, and clean process shutdown.
8. Package and test Windows x64 and ARM64, macOS x64 and ARM64, and Linux x64 and AArch64 separately where those targets are intended.
9. Check installer size, dynamic-library loading, signing/notarisation, legal notices, and uninstall/repair behaviour.
10. Obtain owner approval for the exact crate features, native archives, and package list before changing a production Cargo manifest.

## Decision

**Keep Sherpa-ONNX 2.0.1 as the approved engineering direction, but do not add it to a Brightdesk Cargo manifest or customer installer until the gates above are complete.** Its Rust API and platform assets make it a practical candidate. Its build-time download fallback is specifically incompatible with Brightdesk's controlled offline build requirement unless the build is explicitly provisioned and network-isolated.

## Rust adapter integration design

The source-reviewed Brightdesk integration plan is now recorded in [Sherpa-ONNX Rust ASR integration design](SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md). It distinguishes native `OnlineRecognizer` streaming from offline utterance recognition, clarifies that Qwen3's VAD microphone example performs repeated offline decode rather than native online decode, and defines the bounded worker/session boundary.

The v2.0.1 build script confirms that setting `SHERPA_ONNX_ARCHIVE_DIR` makes it fail when the exact expected archive is missing; without this variable, the build script may download a release archive. `SHERPA_ONNX_LIB_DIR` is also supported but only checks that the path is a directory, so Brightdesk must independently verify the archive and extracted native-file inventory before using it.

The v2.0.1 release API publishes different archive sizes for static and shared variants. For three desktop targets, the shared `-lib` archive sizes are 8,730,600 bytes (macOS ARM64), 7,899,712 bytes (Windows x64 MT Release), and 9,710,131 bytes (Linux x64); their corresponding static `-lib` archives are 20,829,454, 122,863,596, and 22,694,241 bytes. These compressed archive sizes are not a complete installer-size comparison. Shared linking has runtime-library packaging obligations, while static linking changes the size and notice footprint of the final executable. No linkage mode is selected by this audit.

## Sources

- Exact upstream release and asset digests: https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1
- Exact v2.0.1 tag commit: https://github.com/k2-fsa/sherpa-onnx/commit/af2d8d81dbfa61c4cea4c568da78f3982edca005
- Wrapper Cargo manifest: https://github.com/k2-fsa/sherpa-onnx/blob/af2d8d81dbfa61c4cea4c568da78f3982edca005/sherpa-onnx/rust/sherpa-onnx/Cargo.toml
- Sys Cargo manifest: https://github.com/k2-fsa/sherpa-onnx/blob/af2d8d81dbfa61c4cea4c568da78f3982edca005/sherpa-onnx/rust/sherpa-onnx-sys/Cargo.toml
- Build script: https://github.com/k2-fsa/sherpa-onnx/blob/af2d8d81dbfa61c4cea4c568da78f3982edca005/sherpa-onnx/rust/sherpa-onnx-sys/build.rs
- Upstream source licence: https://github.com/k2-fsa/sherpa-onnx/blob/af2d8d81dbfa61c4cea4c568da78f3982edca005/LICENSE
- Rust API documentation: https://docs.rs/sherpa-onnx/2.0.1/sherpa_onnx/
