# Historical Sherpa-ONNX 2.0.3 native archive verification

**Superseded:** 11 December 2026. This manifest and verifier apply only to the former v2.0.3 release. Do not use them for current provider integration. Use the separate [v2.0.4 native archive verification guide](SHERPA-ONNX-2.0.4-NATIVE-ARCHIVE-VERIFICATION.md).

**Status:** a version-specific local archive verifier and metadata manifest are present on the draft language/ASR integration branch. No Sherpa archive has been downloaded or independently hashed by Brightdesk, and no runtime/native dependency is admitted.

## Scope

The manifest records the exact GitHub Releases API asset filename, byte size and published SHA-256 for both static and shared archives across six desktop Rust targets (twelve candidate archive records total):

- Windows x64 and ARM64 (`*-pc-windows-msvc`)
- macOS x64 and ARM64 (`*-apple-darwin`)
- Linux x64 and ARM64 (`*-unknown-linux-gnu`)

The manifest source is `data/sherpa-onnx-2.0.3-native-archives.json`. Its digest status explicitly remains `upstream_metadata_only_not_independently_recalculated`. The version-specific verifier is `scripts/verify-sherpa-onnx-2.0.3-native-archive.mjs`.

The v2.0.1 manifest and verifier remain unchanged and must only be used for v2.0.1 shared archives. Do not point the 2.0.1 verifier at the 2.0.3 release or manifest.

## Running the verifier

First obtain the exact archive through an authorised Brightdesk-controlled intake process and place it in a pre-provisioned directory. This verifier does not download, extract, unpack, install or perform network access.

Example for Apple Silicon using a shared archive:

~~~bash
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/.cache/sherpa-onnx/2.0.3"
npm run verify:sherpa-onnx-2.0.3-archive -- --target aarch64-apple-darwin --linkage shared
~~~

Example for Windows x64 using a static archive:

~~~bash
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/.cache/sherpa-onnx/2.0.3"
npm run verify:sherpa-onnx-2.0.3-archive -- --target x86_64-pc-windows-msvc --linkage static
~~~

The verifier requires both an exact Rust target triple and an explicit `static` or `shared` linkage choice. Only target/linkage pairs present in the checked-in manifest are accepted. An absent file, wrong size, wrong digest, symbolic link, directory, unsafe path, file replacement or FIFO race fails closed. It hashes the opened file descriptor and checks file identity before and after reading.

A successful result means only that the local archive bytes match the digest recorded in the manifest. The digest value itself originated in GitHub Releases API metadata; the tool does not independently authenticate GitHub or the release. It does **not** approve any native-library licence, redistribution right, software supply-chain risk, runtime compatibility, native load, model, or installer.

## Test coverage

The dependency-free Node.js test file is `tests/sherpa-onnx-2.0.3-native-archive.test.mjs`. It covers static/shared selection, unknown targets/linkages, missing inputs, symlink and directory rejection, size/digest mismatch, unsafe filenames, release/version/provenance mismatch, strict arguments, exact six-target/two-linkage manifest enforcement, target/linkage-specific filenames, the twelve-record metadata shape and a FIFO replacement race.

Focused local command:

~~~bash
node --test tests/sherpa-onnx-2.0.3-native-archive.test.mjs
~~~

The current local development run used Node.js 22.16.0 and passed all 20 tests. The repository pins Node.js 26.14.0; exact-version CI verification remains outstanding.

## Remaining gates

- [ ] Acquire each required archive through controlled intake and independently recalculate SHA-256 from downloaded bytes.
- [ ] Inventory the extracted native files, symlinks, dynamic dependencies and notices for the selected linkage.
- [ ] Complete direct/transitive/build dependency, licence, security and redistribution review.
- [ ] Decide static versus shared linkage only after packaged Windows/macOS/Linux load, signing, installer, update and uninstall tests.
- [ ] Keep the Sherpa dependency out of Cargo.toml and Cargo.lock until the exact Rust/native dependency graph is admitted.
- [ ] Generate Cargo.lock using the pinned Rust 1.100.1 toolchain; never hand-edit it.
- [ ] Prove a clean, network-blocked build using verified pre-provisioned archives and an isolated Cargo target directory.
- [ ] Prove native loading and offline packaged operation for each supported target.

The upstream Sherpa build script can use `ureq` directly to download a missing archive. `CARGO_NET_OFFLINE=true` alone does not stop that fallback; the full build must also run with outbound network access blocked independently.
