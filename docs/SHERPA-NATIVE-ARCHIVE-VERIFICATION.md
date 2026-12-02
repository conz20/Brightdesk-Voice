# Historical Sherpa-ONNX 2.0.1 native archive verification

**Status:** historical build-preparation guide for v2.0.1 shared archives only. The [v2.0.3 candidate audit](SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md) records the current release metadata. The existing verifier and JSON manifest do not validate v2.0.3.

## Purpose

The v2.0.1 Rust build script can obtain its matching native-library archive from the internet when no pre-provisioned archive directory is supplied. This guide and its verifier only cover v2.0.1 shared archives. Do not use them to verify v2.0.3, and do not allow any upstream download fallback during a Brightdesk build.

This repository now records the exact shared-library archive expected for six desktop Rust targets and provides a local verifier. The verifier:

- requires an explicit existing SHERPA_ONNX_ARCHIVE_DIR;
- accepts only a reviewed target triple and exact archive filename;
- rejects a missing file, symbolic link, directory, FIFO/special file, malformed metadata, or path-traversal filename;
- checks the exact byte size and SHA-256 from the upstream release asset metadata;
- opens with no-follow and non-blocking flags where supported, then hashes the opened file descriptor and checks file identity/metadata before and after reading;
- never downloads, extracts, installs, or contacts a network service.

## Reviewed archive records

Source: the GitHub Releases API for the immutable Sherpa-ONNX v2.0.1 release. The recorded digests are the release asset digest fields. They are integrity references, not licence approvals.

| Rust target | Exact shared archive | Bytes | SHA-256 |
|---|---|---:|---|
| x86_64-pc-windows-msvc | sherpa-onnx-v2.0.1-win-x64-shared-MT-Release-lib.tar.bz2 | 7,899,712 | afa4de3ca4ab0afd53bb4aab40d28ee15608364b549ffc0fe0caf6489bfc39a5 |
| aarch64-pc-windows-msvc | sherpa-onnx-v2.0.1-win-arm64-shared-MT-Release-lib.tar.bz2 | 7,578,353 | dafeaf85cb74b2142413052a52b5b8d33f34c68c64bf919f5fde60ec1104e1cf |
| x86_64-apple-darwin | sherpa-onnx-v2.0.1-osx-x64-shared-lib.tar.bz2 | 9,956,644 | be9042971c5d1b14da76a960534d2a8cdb6f0e5e02f5e1dc8bddff8576359bdd |
| aarch64-apple-darwin | sherpa-onnx-v2.0.1-osx-arm64-shared-lib.tar.bz2 | 8,730,600 | e2d57ad9c83803d6c48f259caa66e44879bd4c4724c61f0d51a277b411bffb1d |
| x86_64-unknown-linux-gnu | sherpa-onnx-v2.0.1-linux-x64-shared-lib.tar.bz2 | 9,710,131 | 532c45bbd41036d83cd70606797529aa8086c2053395a58967736c727625b120 |
| aarch64-unknown-linux-gnu | sherpa-onnx-v2.0.1-linux-aarch64-shared-cpu-lib.tar.bz2 | 12,500,491 | 15bd737eae467da32ec97e3740a329a535fd21e33caca4f327b0081451d11533 |

The machine-readable source is data/sherpa-onnx-2.0.1-native-archives.json.

## Running the local verifier

First, place the archive obtained through the authorised Brightdesk-controlled intake process in a pre-provisioned directory. Do not let the verifier download it.

Example for an Apple Silicon Mac:

~~~bash
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/.cache/sherpa-onnx/2.0.1/shared"
node scripts/verify-sherpa-native-archive.mjs --target aarch64-apple-darwin
~~~

Use the exact target triple for the archive that was provisioned. The same SHERPA_ONNX_ARCHIVE_DIR is the directory expected by the Sherpa build script. The verifier does not run Cargo or grant permission for a Cargo build; it only confirms that the already-present archive matches the reviewed release metadata.

## Scope and limitations

- Only the six target triples listed above are currently recorded. Universal macOS, musl Linux, other Windows CRT/configuration variants, GPU archives, Android and iOS are not accepted by this verifier.
- The current target list selects shared libraries. It does not decide whether shared or static linkage is best for final packaging.
- A matching release digest does not prove the licence or redistribution rights for ONNX Runtime, codecs, tokenizers, system libraries, or other files inside the archive.
- The archive contents still need a controlled extraction, full file inventory, security review, attribution/NOTICE review, native load test, and offline build proof for each target.
- The upstream build script can use a network downloader. The verifier itself has no network code, but a future Cargo build must also run in a network-blocked environment and must pass the verified archive directory through to the build script.
- This helper is not a model-pack verifier and does not approve model weights or language claims.

## Tests

Run the dependency-free tests with:

~~~bash
node --test tests/sherpa-native-archive.test.mjs
~~~

The suite contains 15 tests using temporary fixture files. It includes a race simulation that replaces a checked regular file with a FIFO immediately before open and confirms the verifier rejects it without hanging. The suite does not download or unpack runtime archives.
