# Native-host CI verification and dependency evidence

**Scope:** Linux build/test evidence for the shared Brightdesk Voice adapter and isolated Rust native-host prototype. It is not proof of physical microphone capture, speech recognition or cross-platform release readiness.

## Latest exact-head validation

The latest complete exact-head run is [GitHub Actions run #50393623428](https://github.com/conz20/Brightdesk-Voice/actions/runs/50393623428), for commit `f02d5fa51bfaeea7265363105696084d59257275` on branch `integration/rust-native-host-current-bridge-2026-12-19`.

The workflow used Node.js **26.14.0** and Rust/Cargo **1.100.1** on GitHub-hosted Ubuntu. Every job step succeeded:

1. Node.js language/model validators and bridge tests: **158 passed, 0 failed**.
2. Generate the separate native-host Cargo lock snapshot, then fetch its exact dependency sources with `--locked`.
3. Fetch all locked shared-workspace target dependencies.
4. Formatting checks for both Cargo workspaces.
5. Shared Rust workspace: **255 tests passed, 0 failed**.
6. Native-host Rust tests: **9 passed, 0 failed**.
7. Clippy for both workspaces with warnings denied.
8. Offline Linux release build of `brightdesk-voice-native-host`.
9. Capture dependency metadata/tree and SHA-256 checksums; upload the evidence artifact.

The total is 158 Node tests plus 264 Rust tests across the shared crates and native-host package. The workflow generates the separate `native-host/Cargo.lock` for each run, uses it with `--locked` for the remaining native-host steps, and stores it in the run artifact. It is **not committed** to the branch. Consequently, compatible transitive crate versions may change between runs until a fully verified exact lockfile is committed. This is a known reproducibility gap, not a completed dependency freeze.

## Captured artifact

GitHub uploaded artifact **17269058041**, named `brightdesk-voice-native-host-0491506409774d5fca49766e252c791fd1f667eb`. Its ZIP SHA-256 is:

```text
94f5584b60380ad12ce11845d0b7b119fba4f45a1eae3dfa0558d13f8a72c0d7
```

The artifact contains the generated 859-line `Cargo.lock`, `cargo-metadata.json`, `cargo-tree.txt`, the Linux release executable and its checksum receipt. The receipt records:

- `native-host/Cargo.lock`: `1ef32462283b179aeb672cbe591ed2bd19f32b641b0859a78f826cb86d4398e7`
- Linux release executable: `51886304593f103e6cec21d4b5ca755c2c4133ee21f651d2dc7eade3d415f9c0`

The artifact is a temporary CI artifact, not a committed lockfile or signed cross-platform release.

## Dependency metadata review

The generated Cargo metadata reported **91 packages**: three Brightdesk workspace packages and 88 registry packages. All 91 had a non-empty declared licence expression in the metadata snapshot. Expressions include MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, Unlicense and Unicode-3.0 combinations. The direct native-host JSON dependency is `serde_json 1.0.157` (MIT OR Apache-2.0); CPAL 0.18.2 declares Apache-2.0.

This is a metadata completeness check only. It does **not** verify the exact licence text shipped by every crate, copyright/notice obligations, security advisories or the terms for target-specific native system libraries. Linux ALSA development headers were installed on the runner; the Linux executable still requires an appropriate runtime audio library. macOS and Windows native dependencies need separate build and notice reviews.

Do not treat this record as a completed SBOM, security audit, third-party notice set or redistribution approval.

## What this proves

Verified for commit `f02d5fa51bfaeea7265363105696084d59257275` on GitHub-hosted Linux:

- Node validators, V1 bridge tests, native-engine adapter tests, ESM/CommonJS package-export tests, main-frame security checks, terminal-event replay guards, owner-navigation cancellation and bounded transcript-segment tracking passed.
- Rust formatting, 255 shared-workspace tests, nine native-host tests and Clippy passed.
- The native-host executable compiled in release mode with Cargo network access disabled after the dependency fetch.
- The bounded JSON-lines protocol and CPAL input-device enumeration code compile and pass their current unit tests.
- The native-host Cargo lock snapshot and its dependency metadata were captured in the run artifact.

## What is not implemented or verified

- Physical microphone capture, permission prompts or opening a CPAL stream.
- A running `DictationSession` inside the native process.
- A production ASR provider, approved model weights, inference, transcript output or measured recognition accuracy.
- Hardware acceptance on Linux, macOS or Windows.
- macOS/Windows compilation, packaging, signing, installation, upgrade/uninstall or runtime dependency checks.
- Production configuration in any Brightdesk product or any of the ten product editor insertion adapters.
- A committed native-host lockfile and fixed transitive dependency graph.
- Full dependency licence-text review, transitive notices, vulnerability review or model redistribution approval.

The native executable deliberately returns `model-unavailable` for a valid Start request. It does not open the microphone while no approved local recognizer/model is installed.

## Follow-up gates

1. Reconcile the generated lockfile with the source tree and commit the exact verified file only after its Git blob/checksum is independently confirmed; then change CI to use that committed file without regenerating.
2. Complete source-level licence, copyright/notice and security review of the full transitive crate graph and target-native libraries.
3. Connect explicit device selection to real CPAL capture and the existing Rust dictation-session lifecycle.
4. Admit an offline ASR runtime/model only after independent provenance, hash, licence, native dependency and language-quality review.
5. Implement and test real partial/final transcript events and stop/cancel semantics.
6. Run real hardware and packaging acceptance on Windows, macOS and Linux before any product exposes microphone controls.
