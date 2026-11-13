# Model and dependency provenance register

Entries marked candidate or pending are not approved for production or redistribution. CPAL 0.18.2 has separate owner approval for engineering implementation in issue #5; its production/release and platform verification gates remain open.

## Audio I/O candidates

| Item | Role | Source | Missing evidence | Decision |
|---|---|---|---|---|
| CPAL 0.18.2 | Owner-approved cross-platform device I/O adapter direction | Exact tag commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7` | Exact workspace lockfile, complete resolved dependency/licence/security review, offline build, native-library notices/redistribution review, and per-platform hardware tests | Approved for engineering implementation under issue #5; not yet built, platform-verified, or approved for customer release. See [CPAL audit](CPAL-0.18.2-CANDIDATE-AUDIT.md). |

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

## Voice-conversion research candidates

| Item | Role | Source | Missing evidence | Decision |
|---|---|---|---|---|
| MeanVC2 | Research benchmark for streaming latency and quality only | https://github.com/MeanVC/MeanVC2 | Exact code commit, code licence, weights, training-data terms, dependencies, model terms, hashes, compatibility, and offline packaging | Not approved |

## Excluded reference material

The archived Storytold realtime-voice-conversion project may be consulted only for high-level lessons. Its repository does not establish source reuse rights. Do not copy or fork its code, assets, models, or documentation.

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


## Owner-approved engineering implementation update — 13 November 2026

Issue #5 explicitly authorises CPAL 0.18.2 for cross-platform audio-device enumeration and microphone capture. The remaining dependency and platform checks are acceptance gates, not a rejection of the selected implementation direction.

A provider-neutral device catalogue is now being added in draft PR #11. It separates device IDs, names, input/output capability, and current default selections from CPAL-specific handles. Its selection rules require an explicit missing-device error rather than silently switching from a user's chosen microphone to another device.

No CPAL dependency or native library has yet been added to the Cargo manifests. The exact workspace lockfile and offline-build proof still require the pinned Rust toolchain.
