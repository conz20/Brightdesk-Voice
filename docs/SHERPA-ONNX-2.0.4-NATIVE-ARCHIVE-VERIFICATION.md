# Sherpa-ONNX 2.0.4 native archive verification

**Status:** a dedicated v2.0.4 metadata manifest, version-specific local verifier, and regression tests are present on the draft language/ASR integration branch. No release archive has yet been independently downloaded and hashed by Brightdesk. Sherpa remains a candidate only; no runtime/native dependency is admitted.

## Scope and provenance

The manifest `data/sherpa-onnx-2.0.4-native-archives.json` records GitHub Releases API asset filename, byte size and published SHA-256 values for both static and shared archive options across six desktop Rust target triples (twelve archive records):

- Windows x64 and ARM64 (`*-pc-windows-msvc`)
- macOS x64 and ARM64 (`*-apple-darwin`)
- Linux x64 and ARM64 (`*-unknown-linux-gnu`)

Upstream release: [Sherpa-ONNX v2.0.4](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4), published 9 December 2026, exact tag commit `4d40f91e0ddedf4bc7937aee5a2ca5862785a745`.

The recorded digest status is explicitly `upstream_metadata_only_not_independently_recalculated`. The manifest records official release metadata; it is not yet a Brightdesk archive-intake attestation.

The v2.0.3 and v2.0.1 manifests/verifiers remain version-specific and unchanged. Never pass one release's archive to a different version's verifier.

## Why 2.0.4 is now the current candidate

- **Windows ARM64 static linking:** the v2.0.3 crate README documents that its original Windows ARM64 static archive requires MSVC 14.52; MSVC 14.44 and 14.51 can fail with unresolved `__std_*` STL helper symbols. The v2.0.4 release workflow explicitly builds with MSVC 14.44 and extracts, links and runs a Rust probe against the actual static release archive. See [upstream PR #4453](https://github.com/k2-fsa/sherpa-onnx/pull/4453). This is a materially better baseline for Brightdesk's Windows ARM64 compatibility evaluation, but Brightdesk still needs its own build/link proof.
- **Streaming punctuation:** v2.0.4 adds the per-stream option `keep_leading_punct=1`. It preserves leading punctuation in streaming results after endpoint resets; the default remains unchanged, and stream options survive `Reset()`. See [upstream PR #4454](https://github.com/k2-fsa/sherpa-onnx/pull/4454). The Rust `OnlineStream` wrapper already exposes `set_option(&str, &str)`, so the provider can set this explicitly for transcript segment joining without adding a custom FFI layer.

The Rust wrapper and sys crate are both version 2.0.4 and declare Apache-2.0. That does not grant redistribution rights for the native archives' complete contents or for any model weights. Full dependency, native library, notice, security and model-rights reviews remain separate gates.

## Running the verifier

First obtain the exact archive through an authorised Brightdesk-controlled intake process and place it in a pre-provisioned directory. This verifier performs no download, extraction, installation or network access.

Example for Apple Silicon using a shared archive:

~~~bash
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/.cache/sherpa-onnx/2.0.4"
npm run verify:sherpa-onnx-2.0.4-archive -- --target aarch64-apple-darwin --linkage shared
~~~

Example for Windows ARM64 using a static archive:

~~~bash
export SHERPA_ONNX_ARCHIVE_DIR="$PWD/.cache/sherpa-onnx/2.0.4"
npm run verify:sherpa-onnx-2.0.4-archive -- --target aarch64-pc-windows-msvc --linkage static
~~~

The verifier requires an exact Rust target triple and an explicit `static` or `shared` linkage. It validates the complete six-target/two-linkage manifest before verifying a file, enforces the exact upstream filename for each target/linkage pair, and rejects missing or unsafe files, symbolic links, directories, path traversal, mismatched sizes/digests and file-replacement races. It hashes an opened file descriptor and checks file identity around the read.

A successful result means only that the local archive bytes match the digest recorded in the manifest. The expected digest itself remains upstream GitHub Releases API metadata until Brightdesk independently recalculates it from the downloaded bytes. A match does **not** approve native-library licences, redistribution, security, runtime compatibility, native loading, model weights or installer packaging.

## Test coverage

The dependency-free test file is `tests/sherpa-onnx-2.0.4-native-archive.test.mjs`. It carries the 20-case suite for static/shared selection, exact targets and filenames, complete manifest enforcement, malformed metadata, symbolic links, unsafe paths, missing files, byte-size/digest mismatch, strict CLI arguments and FIFO replacement.

Focused command:

~~~bash
node --test tests/sherpa-onnx-2.0.4-native-archive.test.mjs
~~~

The exact 20-case suite is based on the tested v2.0.3 verifier and is being carried forward to v2.0.4. Record the local result and runtime version when the v2.0.4 copy is executed. The repository pins Node.js 26.14.0; exact-version CI remains outstanding until that manual workflow is run.

## Remaining admission gates

- [ ] Obtain the required archives through controlled intake and independently recalculate every SHA-256 from the downloaded bytes.
- [ ] Inventory extracted native files, symlinks, dynamic dependencies, notices and bundled third-party libraries for the selected linkage.
- [ ] Complete direct, transitive and build dependency review, licence/attribution/NOTICE review, security review and redistribution approval.
- [ ] Decide static versus shared only after Windows, macOS and Linux native load, signing, installer, update and uninstall tests. Shared archives are smaller; that alone does not decide packaging or licensing.
- [ ] For Windows ARM64 static, reproduce the upstream MSVC 14.44 archive-link test using Brightdesk's pinned Rust toolchain and supported MSVC toolset.
- [ ] Keep Sherpa out of Cargo.toml and Cargo.lock until the exact wrapper/sys pair and native dependency graph are approved.
- [ ] Generate Cargo.lock using Rust 1.100.1. Never hand-edit or infer lockfile records.
- [ ] Prove a clean build using verified pre-provisioned archives, a fresh isolated `CARGO_TARGET_DIR`, and outbound network blocked for the entire build.
- [ ] Prove native loading and offline packaged operation on every supported target.
- [ ] Test the streaming punctuation option through Brightdesk's provider adapter, including endpoint reset and transcript joining. Do not rely on the upstream default; set the option explicitly when required.
- [ ] Admit and validate model resources separately, including model licence, exact files, provenance, language claims, memory limits, quality and offline use.

The v2.0.4 sys build script still has a direct `ureq` download fallback when the expected archive is not provisioned. `CARGO_NET_OFFLINE=true` alone is insufficient; the complete build must also run with outbound network access blocked independently.
