# Native-host CI verification and dependency evidence

**Scope:** Linux build/test evidence for the shared Brightdesk Voice adapter and isolated Rust native-host prototype. It is not proof of physical microphone capture, speech recognition or cross-platform release readiness.

## Exact validated source revision

The latest complete exact-head run for the adapter code was [GitHub Actions run #50390960147](https://github.com/conz20/Brightdesk-Voice/actions/runs/50390960147), run number 88, for commit `a75fd6aeef724100d7deaf5b9d73892964fe6daf` on branch `integration/rust-native-host-current-bridge-2026-12-19`.

The workflow used Node.js **26.14.0** and Rust/Cargo **1.100.1** on GitHub-hosted Ubuntu. Every job step succeeded:

1. Node.js language/model validators and bridge tests: **155 passed, 0 failed**.
2. Generate the isolated native-host Cargo.lock and fetch the exact locked sources and shared-workspace target dependencies.
3. Formatting checks for both Cargo workspaces.
4. All shared Rust workspace test suites passed.
5. Native-host Rust tests: **9 passed, 0 failed**.
6. Clippy for both workspaces with warnings denied.
7. Offline Linux release build of `brightdesk-voice-native-host`.
8. Capture dependency metadata/tree and SHA-256 checksums; upload the evidence artifact.

The workflow's lockfile is generated during CI because `native-host/Cargo.lock` is not yet committed. The artifact preserves the exact resolved dependency set for this run, but future builds can resolve newer compatible transitive versions until that lockfile is checked into source control.

## Captured artifact

GitHub uploaded artifact **17269160206**, named `brightdesk-voice-native-host-a75fd6aeef724100d7deaf5b9d73892964fe6daf`. Its ZIP SHA-256 is:

```text
7d3edcbdb7d24e0c17fdce2119dad750f04b180bcaf5423d17653f93b8e9fef1
```

The artifact contains the generated 859-line `Cargo.lock`, `cargo-metadata.json`, `cargo-tree.txt`, the Linux release executable and its checksum receipt. The receipt records:

- `native-host/Cargo.lock`: `1ef32462283b179aeb672cbe591ed2bd19f32b641b0859a78f826cb86d4398e7`
- Linux release executable: `51886304593f103e6cec21d4b5ca755c2c4133ee21f651d2dc7eade3d415f9c0`

The artifact is a temporary CI artifact, not a committed repository lockfile or signed cross-platform release.

## Dependency metadata review

The generated Cargo metadata reported **91 packages**: three Brightdesk workspace packages and 88 registry packages. All 91 had a non-empty declared licence expression in the metadata snapshot. Expressions include MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, Unlicense and Unicode-3.0 combinations. The direct native-host JSON dependency is `serde_json 1.0.157` (MIT OR Apache-2.0); CPAL 0.18.2 declares Apache-2.0.

This is a metadata completeness check only. It does **not** verify the exact licence text shipped by every crate, copyright/notice obligations, security advisories or the terms for target-specific native system libraries. Linux ALSA development headers were installed on the runner; the Linux executable still requires an appropriate runtime audio library. macOS and Windows native dependencies need separate build and notice reviews.

Do not treat this record as a completed SBOM, security audit, third-party notice set or redistribution approval.

## What this proves

Verified for the cited commit on GitHub-hosted Linux:

- Node validators, V1 bridge tests, native-engine adapter tests, ESM/CommonJS package-export tests, main-frame security checks, terminal-event replay guards and owner-navigation cancellation tests passed.
- Rust formatting, shared workspace tests, native-host tests and Clippy passed.
- The native-host executable compiled in release mode with Cargo network access disabled after dependency fetch.
- The bounded JSON-lines protocol and CPAL input-device enumeration code compile and pass their current unit tests.

## What is not implemented or verified

- Physical microphone capture, permission prompts or opening a CPAL stream.
- A running `DictationSession` inside the native process.
- A production ASR provider, approved model weights, inference, transcript output or measured recognition accuracy.
- Hardware acceptance on Linux, macOS or Windows.
- macOS/Windows compilation, packaging, signing, installation, upgrade/uninstall or runtime dependency checks.
- Production configuration in any Brightdesk product or any of the ten product editor insertion adapters.
- Full dependency licence-text review, transitive notices, vulnerability review or model redistribution approval.

The native executable deliberately returns `model-unavailable` for a valid Start request. It does not open the microphone while no approved local recognizer/model is installed.

## Follow-up gates

1. Commit the generated `native-host/Cargo.lock` from the validated artifact and change CI to use the committed lockfile with `--locked` instead of regenerating it.
2. Complete source-level licence, copyright/notice and security review of the full transitive crate graph and target-native libraries.
3. Connect explicit device selection to real CPAL capture and the existing Rust dictation-session lifecycle.
4. Admit an offline ASR runtime/model only after independent provenance, hash, licence, native dependency and language-quality review.
5. Implement and test real partial/final transcript events and stop/cancel semantics.
6. Run real hardware and packaging acceptance on Windows, macOS and Linux before any product exposes microphone controls.
