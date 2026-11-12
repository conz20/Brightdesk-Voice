# Model and dependency provenance register

Entries marked candidate or pending are not approved for production, redistribution, or runtime use.

## Audio I/O candidates

| Item | Role | Source | Missing evidence | Decision |
|---|---|---|---|---|
| CPAL 0.18.2 | Possible cross-platform device I/O adapter | Exact tag commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7` | Full resolved dependency/licence/security review, offline build, native-library redistribution review, and per-platform hardware tests | Candidate only; static manifest audit recorded in [CPAL candidate audit](CPAL-0.18.2-CANDIDATE-AUDIT.md); not approved |

### CPAL 0.18.2 evidence snapshot — 12 November 2026

- The exact tagged manifest states version 0.18.2, Apache-2.0, Rust 2021 edition, and MSRV 1.85.
- The tagged changelog dates this release to 16 August 2026.
- The tagged README lists Linux/ALSA, macOS/CoreAudio, and Windows/WASAPI as default backends. Linux builds require ALSA development files.
- Do not enable the optional ASIO feature in the initial proof of concept; its documented build process can fetch a vendor SDK, which conflicts with the no-surprise-download rule.
- Upstream's current development changelog identifies 0.19.0 as unreleased and documents API changes. Do not use an unpinned main-branch build or float versions.
- This evidence snapshot does not replace the required audit of CPAL's complete dependency tree or Brightdesk platform support policy.

References:
- https://github.com/RustAudio/cpal/blob/v0.18.2/Cargo.toml
- https://github.com/RustAudio/cpal/blob/v0.18.2/LICENSE
- https://github.com/RustAudio/cpal/blob/v0.18.2/README.md
- https://github.com/RustAudio/cpal/blob/v0.18.2/CHANGELOG.md
- https://github.com/RustAudio/cpal/blob/master/CHANGELOG.md
- https://github.com/RustAudio/cpal/blob/master/UPGRADING.md

## Speech-to-text runtime candidates

| Item | Role | Source | Missing evidence | Decision |
|---|---|---|---|---|
| Sherpa-ONNX 2.0.1 | Local offline/streaming ASR runtime and possible Rust model adapter | https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.1 | Exact native and transitive dependency tree, archive hashes, offline builds, redistribution notices, and each model's independent rights | Candidate only; see [candidate audit](SHERPA-ONNX-2.0.1-CANDIDATE-AUDIT.md) |

## Excluded reference material

Do not introduce voice-conversion, voice-cloning, or remote speech services into this dictation repository.

## Sherpa-ONNX 2.0.1 evidence snapshot — 13 November 2026

The 2.0.1 Rust crate exposes safe wrappers for offline and streaming recognizers. Its documentation describes static native linking by default and automatic prebuilt archive retrieval during build. It supports using `SHERPA_ONNX_ARCHIVE_DIR` for pre-downloaded archives, enabling a controlled offline build after each archive has been verified and staged. The documented native archives cover Linux x86_64/aarch64, macOS x86_64/arm64, and Windows x86_64/arm64.

The Rust crate's direct dependency metadata lists `serde`, `serde_json`, and exact `sherpa-onnx-sys 2.0.1`. The upstream engine declares Apache-2.0. This does not establish rights for native libraries, ONNX Runtime components, model weights, tokenizers, or datasets. No Cargo dependency has been added; complete audit and owner approval remain required.

References:
- https://docs.rs/crate/sherpa-onnx/2.0.1
- https://docs.rs/sherpa-onnx/2.0.1/sherpa_onnx/
- https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1
- https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.1/LICENSE

## Required record for each candidate

1. Exact name, version, immutable commit or artifact identifier.
2. Canonical source and retrieval date.
3. SHA-256 hash for each source archive or binary.
4. Exact licence text, copyright notices, attribution, and redistribution obligations.
5. Model-weight licence, training-data provenance, and use restrictions, where applicable.
6. Full dependency tree and notices.
7. Security review and known vulnerabilities.
8. Platform, architecture, accelerator, and toolchain compatibility.
9. Network behavior and reproducible offline build/execution evidence.
10. Artifact size, storage implications, and approved delivery channel.
11. Reviewer, decision date, conditions, and rejection rationale if applicable.

A code licence does not automatically cover model weights or training datasets. A benchmark result is meaningful only with hardware, configuration, input conditions, and measurement method.


### Manifest review update — 12 November 2026

A static review of the exact CPAL 0.18.2 manifest has been recorded in [CPAL-0.18.2-CANDIDATE-AUDIT.md](CPAL-0.18.2-CANDIDATE-AUDIT.md).

- The upstream tag resolves to commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`.
- The default feature set is empty. Windows defaults to WASAPI, macOS to CoreAudio, and Linux to ALSA.
- The direct target dependencies include Windows bindings 0.62, CoreAudio/Objective-C bindings, and Linux ALSA 0.11 plus libc 0.2; all targets use dasp_sample 0.11.
- Linux requires ALSA development files at build time, even when optional JACK, PipeWire, or PulseAudio backends are selected.
- Optional ASIO, JACK, PipeWire, PulseAudio, real-time scheduling, D-Bus, and WASM features remain excluded from the first native proof of concept.
- Preliminary licence metadata has been checked for CPAL and several direct crates only. Full exact-version and transitive licence review is still incomplete.

The manifest review is not an approval. No CPAL dependency has been added to Brightdesk. A Brightdesk-generated lockfile, source hashes, complete transitive notices, security advisory review, offline builds, and hardware verification on every claimed OS remain required.
