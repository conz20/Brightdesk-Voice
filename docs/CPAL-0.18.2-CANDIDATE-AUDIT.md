# CPAL 0.18.2 candidate audit

**Approval status:** CPAL 0.18.2 is the owner-approved engineering direction for microphone/device I/O (see [issue #5](https://github.com/conz20/Brightdesk-Voice/issues/5)). Implementation in a feature branch is authorised. This file remains a static manifest audit: it is not a completed dependency admission, a customer-release approval, or evidence of successful platform builds.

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

## CPAL 0.18.2 stream-error normalization

The Brightdesk capture boundary now represents every published CPAL 0.18.2 `ErrorKind` explicitly. The adapter must map the non-exhaustive enum as follows:

| CPAL 0.18.2 `ErrorKind` | Brightdesk `CaptureStreamError` | Capture policy |
|---|---|---|
| `DeviceBusy` | `DeviceBusy` | Fatal for the current open attempt/session; allow the user to retry after the device is free |
| `DeviceChanged` | `DeviceChanged` | Degraded notification; CPAL says an automatically rerouted stream remains active |
| `DeviceNotAvailable` | `DeviceNotAvailable` | Fatal; selected device is unavailable |
| `HostUnavailable` | `HostUnavailable` | Fatal; audio host/service unavailable |
| `InvalidInput` | `InvalidInput` | Fatal; backend rejected a stream argument or input parameter |
| `PermissionDenied` | `PermissionDenied` | Fatal; surface the operating-system permission action |
| `RealtimeDenied` | `RealtimeDenied` | Degraded notification; capture may continue with increased latency/glitches |
| `ResourceExhausted` | `ResourceExhausted` | Fatal; required operating-system resources are unavailable |
| `StreamInvalidated` | `StreamInvalidated` | Fatal; stream must be rebuilt |
| `UnsupportedConfig` | `UnsupportedConfiguration` | Fatal; select a supported input format/configuration |
| `UnsupportedOperation` | `UnsupportedOperation` | Fatal; requested input operation is unsupported |
| `Xrun` | `Xrun` | Non-fatal glitch notification; mark capture degraded and increment a content-free saturating counter |
| `BackendError` | `BackendFailure` | Fatal; no narrower backend classification is available |
| `Other` | `Other` | Fatal; preserve the catch-all classification |

Because CPAL marks `ErrorKind` as `#[non_exhaustive]`, the future adapter must include a wildcard arm that maps unknown future variants to Brightdesk `Other`. It must not omit any of the 14 variants listed in the pinned 0.18.2 source.

### Xrun handling

The stable numeric capture-error codes are also preserved: `Xrun` remains code `13`, while the newly added `InvalidInput` uses code `14`. This keeps the CPAL adapter branch compatible with the existing provider-neutral capture contract. A regression test checks both enum discriminants and their `from_code` round trips.

CPAL 0.18.2 reports input buffer underruns/overruns as `ErrorKind::Xrun` through the stream error callback on WASAPI and several other backends. Brightdesk records the last normalized error, increments `CaptureHealth::xrun_count()` without storing audio, and transitions active capture to `RunningDegraded`. This differs from a fatal device/host/permission error, which moves the session to `Failed`.

The `Xrun` classification means a potential audio glitch, not a guarantee that every backend continues delivering valid samples indefinitely. The adapter must continue to surface later fatal errors, and hardware tests must confirm callback continuity and recovery on each supported OS. The fake-backend regression verifies Brightdesk's state/counter policy and accepted subsequent samples; it is not a hardware test.

A stream-start failure is distinct from an asynchronous error notification on a running stream. If `StreamTrait::play()` returns an error, `CaptureSession::start()` releases the stream and makes the attempted start terminal (`Failed`), even when that category is normally non-fatal for an already-running stream callback. This avoids reporting a released stream as `RunningDegraded`. A fake-backend regression covers `RealtimeDenied` returned directly from `play()`.

The provider-neutral capture layer contains no CPAL dependency. Its new regression tests are written but have not yet been compiled or executed with the pinned Rust toolchain. Dependency admission, exact lockfile generation, native build verification, and platform tests remain outstanding.

Sources:
- CPAL 0.18.2 `ErrorKind` reference: https://docs.rs/cpal/0.18.2/cpal/enum.ErrorKind.html
- CPAL 0.18.2 source: https://docs.rs/crate/cpal/0.18.2/source/src/error.rs
- CPAL 0.18.2 changelog: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/CHANGELOG.md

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

**Owner-approved for engineering implementation; not yet verified for release.**

Use only the exact pin `cpal = "=0.18.2"` and keep optional features disabled for the first desktop proof of concept. The remaining gates are still mandatory: generate the exact workspace lockfile with Rust 1.99.1, review every resolved direct/transitive/build/target-specific dependency and native notice, check security advisories, prove offline builds with network access blocked, and test device enumeration/capture/shutdown on Windows, macOS and Linux. The owner has approved this engineering direction, so the next feature branch may add the dependency once the lockfile and offline-build evidence are available. No production, installer, or platform-support claim is approved by this static audit.

## Version and Windows compatibility re-check — 13 November 2026

The approved version was checked again against the upstream release and manifest records before adding a dependency.

- The upstream GitHub Releases page identifies **CPAL 0.18.2**, released 16 August 2026, as the latest tagged release. The published docs.rs version history also lists 0.18.2 as the latest published crate version.
- The upstream development `master` manifest currently declares `0.19.0` and Rust edition 2024. That is a development-branch manifest, not a published release. No `v0.19.0` tag/release was found in the current release/tag lookup. Brightdesk must not replace the approved exact 0.18.2 pin with a moving `master` dependency.
- CPAL 0.18.2's tagged manifest keeps `windows` and `windows-core` on the same 0.62 minor line. This resolves the upstream version mismatch documented in [CPAL issue #1242](https://github.com/RustAudio/cpal/issues/1242); the fix was merged in [CPAL PR #1244](https://github.com/RustAudio/cpal/pull/1244) and is listed in the 0.18.2 changelog. Brightdesk still needs its own exact Windows target resolution and build.
- CPAL 0.18.2 declares `default = []`. The first prototype must leave ASIO, JACK, PipeWire, PulseAudio, realtime scheduling, and other optional features disabled unless a documented platform requirement justifies a later review.
- The published docs.rs builds are documentation/build evidence using Rust nightly toolchains. They do not prove Brightdesk's pinned Rust 1.99.1 workspace, offline dependency resolution, target-native compilation, microphone access, or real-device operation.

### Brightdesk admission gate — still blocked

The audio feature branch now includes a backend-neutral `CaptureSession` lifecycle, F32/I16 callback ingestion helpers, typed stream-health reporting, a bounded `RecognitionWorker` that drains the SPSC ring and resamples outside the callback, and six worker integration plus five worker unit tests. These provide the capture-to-recognizer boundary a CPAL adapter will connect, but **no CPAL adapter or physical microphone stream has been added**.

The current branch's `Cargo.lock` still contains only the two local Brightdesk crates; CPAL has not been added. This environment does not have `cargo`, `rustc`, or `rustfmt`. The latest exact-head workflow [43401765839](https://github.com/conz20/Brightdesk-Voice/actions/runs/43401765839) is queued with job `131806106545`; no runner is assigned and no steps have started. Consequently, no CPAL dependency graph, lockfile, transitive licence/security report, offline build, or Rust compile/test result has been produced. See [PR #11](https://github.com/conz20/Brightdesk-Voice/pull/11) for the current engineering branch.

**Decision:** retain the exact `cpal = "=0.18.2"` candidate and do not edit `Cargo.toml` or `Cargo.lock` until the pinned Rust 1.99.1 toolchain is available to resolve and verify it. Then inspect the complete platform-specific dependency graphs and native build scripts, review every licence and security advisory, and prove a network-blocked build from pre-provisioned sources. This is a deliberate admission gate, not a permanent dependency rejection.

## Sources

- Exact tagged manifest: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/Cargo.toml
- Exact tagged release changelog: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/CHANGELOG.md
- Exact tagged licence: https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/LICENSE
- CPAL 0.18.2 platform/backend and Linux build requirements: https://docs.rs/crate/cpal/0.18.2
- CPAL 0.18.2 feature map: https://docs.rs/crate/cpal/0.18.2/features
- CPAL dependency metadata: https://deps.rs/crate/cpal/0.18.2
- Windows bindings licence metadata: https://docs.rs/crate/windows/0.62.2 and https://docs.rs/crate/windows-core/0.62.2
- CoreAudio Rust wrapper metadata: https://docs.rs/crate/coreaudio-rs/0.14.2
- libc licence and MSRV metadata: https://docs.rs/crate/libc/0.2
- dasp_sample package metadata: https://docs.rs/crate/dasp_sample/0.11.0
