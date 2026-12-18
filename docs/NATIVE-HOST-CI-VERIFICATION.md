# Native-host CI verification and dependency evidence

**Scope:** one exact-head GitHub-hosted Linux validation of the isolated Rust native-host prototype and shared Voice bridge. This is build/test evidence, not microphone-to-transcript or cross-platform release approval.

## Exact validated source revision

The native-host implementation at commit `e2975ce6b9526ac3eddd005e15f112a14cbd1fbd` completed two equivalent GitHub Actions runs:

- [Pull-request run #37 (50388200215)](https://github.com/conz20/Brightdesk-Voice/actions/runs/50388200215)
- [Push run #36 (50388192469)](https://github.com/conz20/Brightdesk-Voice/actions/runs/50388192469)

Both used Node.js **26.14.0** and Rust/Cargo **1.100.1** on GitHub-hosted Ubuntu. Every job step completed successfully:

1. Checkout and Linux ALSA development headers.
2. Install the pinned Rust and Node toolchains.
3. Run `npm run check`.
4. Generate the separate `native-host/Cargo.lock` and fetch the locked dependencies.
5. Format-check the shared Cargo workspace and native-host workspace.
6. Run the shared Voice workspace tests and native-host tests offline.
7. Run Clippy for both workspaces with warnings denied.
8. Build the native-host release executable offline.
9. Record Cargo metadata, dependency tree and SHA-256 checksums; upload the evidence artifact.

The push and pull-request runs are on the same source commit, so they are duplicate validation evidence rather than independent code changes.

## Captured artifact

The pull-request run uploaded artifact **17267063841**, named `brightdesk-voice-native-host-63f91bebcf87bab5302aad2515a3f1934124a0bd`. The ZIP SHA-256 reported by GitHub was:

```text
e0d4a7a931f35a7ec94e4a1ef7e659d795bd3af3e7e355b31d4c835de42f2f43
```

The artifact contained the generated 859-line Cargo lockfile, `cargo-metadata.json`, `cargo-tree.txt`, the release executable and its checksum receipt. The receipt recorded:

- `native-host/Cargo.lock`: `1ef32462283b179aeb672cbe591ed2bd19f32b641b0859a78f826cb86d4398e7`
- Linux release executable: `51886304593f103e6cec21d4b5ca755c2c4133ee21f651d2dc7eade3d415f9c0`

The artifact is a temporary CI artifact, not a committed repository lockfile or a signed cross-platform release.

## Dependency metadata review

The generated Cargo metadata reported **91 packages**: three Brightdesk workspace packages and 88 registry packages. All 91 had a non-empty declared licence expression in the metadata snapshot. The expressions include MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, Unlicense and Unicode-3.0 combinations. The direct native-host JSON dependency is `serde_json 1.0.157` (MIT OR Apache-2.0); CPAL 0.18.2 declares Apache-2.0.

This is a metadata completeness check only. It does **not** verify the licence text shipped by every crate, all copyright/notice obligations, security advisories, or the terms for platform-native system libraries. In particular, Linux ALSA development headers were installed on the runner and the packaged Linux executable still requires an appropriate runtime audio library. macOS and Windows runtime/package dependencies need their own build and notices review.

Do not treat this record as a completed SBOM, security audit, third-party notice set or redistribution approval. The Cargo lockfile should be committed and checked with `--locked` in future runs; until then the lockfile is retained only in the CI evidence artifact.

## What this does and does not prove

Verified for the cited commit on GitHub-hosted Linux:

- Node validators and bridge test suite passed.
- Rust formatting, shared workspace tests, native-host tests and Clippy passed.
- The native-host executable compiled in release mode with Cargo network access disabled after dependency fetch.
- The native protocol uses a bounded JSON-lines reader and typed request validation.
- CPAL input-device enumeration code is compiled and its catalogue behavior is covered by fake-catalogue unit tests.

Not verified or implemented:

- Physical microphone capture, permission prompts, or opening a CPAL stream.
- A running `DictationSession` inside the native process.
- Any production ASR provider, model weights, speech-to-text result or measured recognition accuracy.
- Actual audio capture hardware on Linux, macOS or Windows.
- macOS/Windows compilation, packaging, signing, installation, upgrade/uninstall or runtime dependencies.
- Production Brightdesk Electron main/preload configuration in an app, or any of the ten product editor adapters.
- Full dependency licence text, transitive notice, vulnerability or model redistribution approval.

The native executable deliberately returns `model-unavailable` for a valid Start request. It does not open the microphone while no approved local recognizer/model is installed.

## Later source changes

The validation above applies only to commit `e2975ce6b9526ac3eddd005e15f112a14cbd1fbd`. Subsequent changes to the native-engine adapter and its tests require fresh exact-head Node.js 26.14.0 and Rust 1.100.1 CI before they can be marked verified. See the current [native-host README](../native-host/README.md) and [V1 protocol](NATIVE-HOST-JSONL-PROTOCOL.md).
