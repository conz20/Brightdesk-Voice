# CPAL 0.18.2 candidate audit

**Status:** static manifest review only. CPAL is **not approved** as a runtime dependency. This document does not authorise adding CPAL to a Cargo manifest.

## Exact source identity

- Package: `cpal`
- Version: `0.18.2`
- Source: https://github.com/RustAudio/cpal
- Tag: `v0.18.2`
- Resolved tag commit: `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`
- Manifest: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/Cargo.toml
- License declared in manifest: Apache-2.0
- Rust edition: 2021
- CPAL-declared MSRV: 1.85
- Brightdesk toolchain: Rust 1.99.1; workspace MSRV: 1.88

The CPAL MSRV is below Brightdesk's current workspace MSRV, so this candidate does not require lowering Brightdesk's Rust version. This is only an MSRV comparison, not a compatibility or build pass.

## Default backend footprint for Brightdesk desktop targets

CPAL 0.18.2 declares `default = []`. Its default backend is selected by target; the optional backends below are not enabled by default.

| Brightdesk target | Default backend | Direct target-specific dependencies declared by the tagged manifest |
|---|---|---|
| Windows | WASAPI | `windows = 0.62`, `windows-core = 0.62` |
| macOS | CoreAudio | `mach2 = 0.6`, `coreaudio-rs = 0.14.2`, `objc2 = 0.6`, `objc2-core-audio = 0.3`, `objc2-audio-toolbox = 0.3`, `objc2-core-audio-types = 0.3`, `objc2-core-foundation = 0.3.1`, `objc2-foundation = 0.3` |
| Linux | ALSA | `alsa = 0.11`, `libc = 0.2` |

All three targets also include the unconditional Rust dependency `dasp_sample = 0.11`.

This table is the direct dependency declaration from CPAL's exact tagged manifest. It is **not** the resolved transitive dependency tree. Version ranges are not exact pins; Brightdesk must generate and review its own committed `Cargo.lock` before considering adoption.

## Native build and runtime requirements

- Linux requires ALSA development files to compile CPAL. On Debian/Ubuntu the documented package is `libasound2-dev`; Fedora uses `alsa-lib-devel`. ALSA is still required even when an optional JACK, PipeWire, or PulseAudio backend is selected.
- Windows uses the Windows WASAPI API and its Windows bindings.
- macOS uses CoreAudio and Objective-C framework bindings.
- The presence of an operating-system backend in CPAL's manifest does not prove Brightdesk's packaging, installer, device permissions, or end-user runtime dependencies are satisfied.
- Each platform requires a successful offline build and device-enumeration/capture/playback test on the relevant OS and architecture before support can be claimed.

## 0.18 release behavior to account for in the capture adapter

The 0.18.2 release changelog reports that audio underruns/overruns (xruns) are surfaced consistently on AAudio, CoreAudio, PipeWire, and WASAPI, and that stream timestamps remain monotonic across device and graph changes. The 0.18.0 upgrade guide records behavior/API changes that the adapter must respect:

- Explicitly call `stream.play()` after building a stream on ALSA, CoreAudio, and JACK; otherwise the capture callback will not start.
- Request the required sample rate explicitly rather than relying on the device default (the default is now 48 kHz).
- Pin the sample format explicitly; do not assume the previous integer-format ranking.
- Match unified errors through `error.kind()` and pass `StreamConfig` by value.

These are implementation requirements for a future CPAL adapter, not proof that CPAL is approved or that a Brightdesk adapter works.

## Optional features: excluded from the first proof of concept

| Feature | Additional requirements / risk | Initial decision |
|---|---|---|
| `asio` | Windows ASIO; requires ASIO drivers and LLVM/Clang for bindings. CPAL's setup instructions describe obtaining the vendor SDK. | **Do not enable.** Conflicts with no-surprise-download policy. |
| `jack` | Separately installed JACK client/server components on supported platforms. | Disabled; no approved requirement. |
| `pipewire` | Separately installed PipeWire development/runtime components on Linux/BSD. | Disabled; no approved requirement. |
| `pulseaudio` | PulseAudio and futures-related dependencies; separately installed system components. | Disabled; no approved requirement. |
| `realtime` | Adds platform-specific thread-priority dependencies; also enables optional ALSA system bindings where applicable. | Disabled until measured need and platform security review. |
| `realtime-dbus` | Enables D-Bus/RTKit scheduling support and requires D-Bus development libraries. | Disabled; no approved requirement. |
| `audioworklet`, `wasm-bindgen` | Browser/WebAssembly APIs and additional web bindings. | Out of scope for the native desktop proof of concept. |
| `custom` | User-defined backend hooks. | Disabled; no approved requirement. |

## Preliminary licence evidence

The CPAL package itself declares Apache-2.0 and ships the Apache 2.0 licence text at its tagged source. Public package metadata for several direct dependencies reports permissive licences:

- `dasp_sample 0.11.0`: MIT OR Apache-2.0.
- `coreaudio-rs 0.14.2`: MIT OR Apache-2.0.
- `windows 0.62.2` and `windows-core 0.62.2`: MIT OR Apache-2.0.
- `libc 0.2`: MIT OR Apache-2.0.

This is not a completed licence review. The exact resolved versions and licence texts for `alsa`, `mach2`, the `objc2` family, every transitive dependency, and any system libraries must be verified from the exact lockfile and source archives. Required attribution, copyright notices, Apache NOTICE obligations, and Brightdesk installer legal-notice generation remain open. Do not infer a full dependency licence result from the top-level CPAL licence.

## Security, provenance, offline, and product constraints

Still required before adoption:

1. Generate a Brightdesk lockfile using the exact CPAL tag source and current Rust 1.99.1 toolchain.
2. Resolve dependencies independently for Windows, macOS, and Linux, including target-specific and build dependencies.
3. Record SHA-256 hashes, exact package versions, source URLs, and licence texts for every resolved dependency.
4. Check the complete resolved set against current RustSec advisories and upstream security notices.
5. Inspect build scripts and native linking behavior; verify no unexpected network access, SDK download, telemetry, or background update behavior.
6. Prove an offline build from a controlled dependency cache/vendor directory, with required native SDK/development packages separately documented and provisioned.
7. Verify Windows, macOS, and Linux device enumeration, permission denial, capture, playback, cancellation, device removal/reconnect, and shutdown on real platform environments.
8. Determine system library redistribution and installer packaging obligations for each supported platform.

The Brightdesk runtime must stay local-first. No audio, transcript, embeddings, voice samples, or device metadata may be uploaded to a cloud service. No external voice API, account, subscription, telemetry, or third-party runtime downloader may be added.

## Decision

**Candidate only — not approved.**

The tagged manifest establishes a plausible native backend mapping and identifies important native build requirements. It does not establish a complete transitive licence/security result, reproducible offline build, Brightdesk platform support, callback suitability, or safe redistribution. Keep CPAL out of Brightdesk manifests until all missing evidence is recorded and the repository owner approves a separate dependency-admission change.

## Sources

- Exact tagged manifest: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/Cargo.toml
- Exact tagged release changelog: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/CHANGELOG.md
- Exact tagged licence: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/LICENSE
- CPAL 0.18.2 platform/backend and Linux build requirements: https://docs.rs/crate/cpal/0.18.2
- CPAL 0.18.2 release notes: https://github.com/RustAudio/cpal/releases/tag/v0.18.2
- CPAL 0.18 upgrade guide: https://docs.rs/crate/cpal/0.18.2/source/UPGRADING.md
- CPAL 0.18.2 feature map: https://docs.rs/crate/cpal/0.18.2/features
- CPAL dependency metadata: https://deps.rs/crate/cpal/0.18.2
- Windows bindings licence metadata: https://docs.rs/crate/windows/0.62.2 and https://docs.rs/crate/windows-core/0.62.2
- CoreAudio Rust wrapper metadata: https://docs.rs/crate/coreaudio-rs/0.14.2
- libc licence and MSRV metadata: https://docs.rs/crate/libc/0.2
- dasp_sample package metadata: https://docs.rs/crate/dasp_sample/0.11.0
