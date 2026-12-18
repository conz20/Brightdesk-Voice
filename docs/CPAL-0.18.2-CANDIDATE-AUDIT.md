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
- Brightdesk toolchain: Rust 1.100.1; workspace MSRV: 1.88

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

The future adapter must map every published CPAL 0.18.2 `ErrorKind` to a Brightdesk-owned content-free category:

| CPAL `ErrorKind` | Brightdesk error | Policy |
|---|---|---|
| `DeviceBusy` | `DeviceBusy` | Fatal for this session; let the user retry once the device is available |
| `DeviceChanged` | `DeviceChanged` | Degraded notification; CPAL documents that an automatically rerouted stream remains active |
| `DeviceNotAvailable` | `DeviceNotAvailable` | Fatal; selected device is unavailable |
| `HostUnavailable` | `HostUnavailable` | Fatal; audio host/service is unavailable |
| `InvalidInput` | `InvalidInput` | Fatal; invalid stream argument or input parameter |
| `PermissionDenied` | `PermissionDenied` | Fatal; surface the operating-system permission action |
| `RealtimeDenied` | `RealtimeDenied` | Non-fatal degraded notice; capture may continue with increased latency or glitches |
| `ResourceExhausted` | `ResourceExhausted` | Fatal; operating-system resource limit reached |
| `StreamInvalidated` | `StreamInvalidated` | Fatal; stream configuration must be rebuilt |
| `UnsupportedConfig` | `UnsupportedConfiguration` | Fatal; choose a supported format/rate/channel configuration |
| `UnsupportedOperation` | `UnsupportedOperation` | Fatal; backend or selected device does not support the operation |
| `Xrun` | `Xrun` | Non-fatal dropout notice; mark capture degraded and increment `xrun_count()` |
| `BackendError` | `BackendFailure` | Fatal; no narrower platform classification is available |
| `Other` | `Other` | Fatal catch-all for otherwise unclassified errors |

Brightdesk keeps the stable numeric assignments `Xrun = 13` and `InvalidInput = 14`. The counter API is `CaptureHealth::xrun_count()`; it saturates rather than wrapping and stores no audio. `InvalidInput` remains fatal because it is not included in the non-fatal error set.

CPAL declares `ErrorKind` as `#[non_exhaustive]`; the adapter must include a wildcard arm mapping any future variant to Brightdesk `Other`. The published v0.18.2 variants and Xrun semantics are documented in the [CPAL 0.18.2 ErrorKind reference](https://docs.rs/cpal/0.18.2/cpal/enum.ErrorKind.html) and [v0.18.2 changelog](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/CHANGELOG.md).

### Xrun and stream-start behavior

CPAL 0.18.2 reports input buffer underruns/overruns as `ErrorKind::Xrun` through its stream-error callback on WASAPI and several other backends. Brightdesk records the latest normalized notification and increments `CaptureHealth::xrun_count()` without storing audio. An Xrun moves active capture to `RunningDegraded`; a later fatal device, host, permission, or resource error must still move the session to `Failed` and remain visible as the original failure reason.

An Xrun is a potential audio glitch, not a guarantee that every backend will continue delivering valid samples indefinitely. The adapter must continue to surface later fatal errors. Platform hardware tests must confirm callback continuity and recovery on Windows, macOS, and Linux. Fake-backend tests prove only Brightdesk's state/counter policy; they are not hardware tests.

A stream-start failure is distinct from an asynchronous notification on a running stream. When `StreamTrait::play()` returns an error, `CaptureSession::start()` releases the stream and makes the attempted start terminal (`Failed`), even when that error category is normally non-fatal for an already-running callback. This avoids reporting a released stream as `RunningDegraded`. A fake-backend regression covers `RealtimeDenied` returned directly from `play()`.


These mappings are provider-neutral capture policy. The CPAL 0.18.2 dependency, input-stream adapter, bounded callback hand-off, and lifecycle safeguards are implemented on the current-main integration branch. Linux software verification passed on the source branch; physical-device behavior remains unverified.

## Preliminary licence evidence

The CPAL package itself declares Apache-2.0 and ships the Apache 2.0 licence text at its tagged source. Public package metadata for several direct dependencies reports permissive licences:

- `dasp_sample 0.11.0`: MIT OR Apache-2.0.
- `coreaudio-rs 0.14.2`: MIT OR Apache-2.0.
- `windows 0.62.2` and `windows-core 0.62.2`: MIT OR Apache-2.0.
- `libc 0.2`: MIT OR Apache-2.0.

This is not a completed licence review. The exact resolved versions and licence texts for `alsa`, `mach2`, the `objc2` family, every transitive dependency, and any system libraries must be verified from the exact lockfile and source archives. Required attribution, copyright notices, Apache NOTICE obligations, and Brightdesk installer legal-notice generation remain open. Do not infer a full dependency licence result from the top-level CPAL licence.

## Security, provenance, offline, and product constraints

Still required before adoption:

1. Generate a Brightdesk lockfile using the exact CPAL tag source and current Rust 1.100.1 toolchain.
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

Use only the exact pin `cpal = "=0.18.2"` and keep optional features disabled for the first desktop proof of concept. The remaining gates are still mandatory: generate the exact workspace lockfile with Rust 1.100.1, review every resolved direct/transitive/build/target-specific dependency and native notice, check security advisories, prove offline builds with network access blocked, and test device enumeration/capture/shutdown on Windows, macOS and Linux. The owner has approved this engineering direction, so the next feature branch may add the dependency once the lockfile and offline-build evidence are available. No production, installer, or platform-support claim is approved by this static audit.

## Version and Windows compatibility re-check — 13 November 2026

The approved version was checked again against the upstream release and manifest records before adding a dependency.

- The upstream GitHub Releases page identifies **CPAL 0.18.2**, released 16 August 2026, as the latest tagged release. The published docs.rs version history also lists 0.18.2 as the latest published crate version.
- The upstream development `master` manifest currently declares `0.19.0` and Rust edition 2024. That is a development-branch manifest, not a published release. No `v0.19.0` tag/release was found in the current release/tag lookup. Brightdesk must not replace the approved exact 0.18.2 pin with a moving `master` dependency.
- CPAL 0.18.2's tagged manifest keeps `windows` and `windows-core` on the same 0.62 minor line. This resolves the upstream version mismatch documented in [CPAL issue #1242](https://github.com/RustAudio/cpal/issues/1242); the fix was merged in [CPAL PR #1244](https://github.com/RustAudio/cpal/pull/1244) and is listed in the 0.18.2 changelog. Brightdesk still needs its own exact Windows target resolution and build.
- CPAL 0.18.2 declares `default = []`. The first prototype must leave ASIO, JACK, PipeWire, PulseAudio, realtime scheduling, and other optional features disabled unless a documented platform requirement justifies a later review.
- The published docs.rs builds are documentation/build evidence using Rust nightly toolchains. They do not prove Brightdesk's pinned Rust 1.100.1 workspace, offline dependency resolution, target-native compilation, microphone access, or real-device operation.

### Brightdesk implementation and remaining admission gates — updated 18 December 2026

Brightdesk's backend-neutral device catalogue, supported-input selection, bounded SPSC audio ring, recognition worker, and coordinated dictation-session lifecycle are established foundations. The CPAL 0.18.2 implementation is now carried onto the current-main integration branch `integration/cpal-0182-on-current-main-2026-12-18`. That branch contains the exact CPAL pin, Cargo-generated `Cargo.lock`, CPAL adapter, module export, callback-safety changes and capture lifecycle regressions. It preserves the current main-branch MIT package metadata and Node.js 26.14.0 / Rust 1.100.1 toolchain pins.

**Software verification evidence:** the exact source commit from which the adapter and capture files were ported, PR #42 head `176c2609670d3b4219b5b8e157d2d4797b4a8e19`, passed the GitHub-hosted Linux validation in [Brightdesk-Assets workflow run #19](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787408828). The run used Rust/Cargo 1.100.1 and Linux ALSA development headers; Cargo lockfile verification, `cargo fmt --all -- --check`, `cargo test --workspace --all-features --locked --quiet` (234 passed, 0 failed, 0 ignored across 14 suites), and Clippy with warnings denied all passed. The adapter source, capture source, module export and Cargo lockfile were compared to the tested PR #42 source and their file blob hashes match; the crate manifest additionally retains the current MIT `license.workspace = true` declaration. The new current-main integration branch still requires its own exact-head CI rerun.

**Not yet verified:** no physical microphone has been opened on Windows, macOS or Linux. No macOS CoreAudio or Windows WASAPI build/hardware acceptance is recorded. The complete target-specific/transitive dependency and native system-library licence/security review, attribution/NOTICE closure, network-blocked build, and installer/legal-notice handling remain open. No real local speech-recognition adapter or model is included; this is microphone capture only, not a microphone-to-transcript feature. No Brightdesk product is yet consuming the shared engine.

The remaining work is to rerun the current-main branch with the pinned toolchain; inspect every dependency/build/native input and applicable licence/security advisory; prove an offline build from pre-provisioned verified inputs; and perform separate device permission, enumeration, capture, unplug/reconnect, cancellation and shutdown acceptance on Windows, macOS and Linux. Keep the change in a draft PR until these gates are addressed. The historical source PRs remain for traceability and must not be merged independently of the current-main port. The runner allocation investigation is tracked in [issue #3](https://github.com/conz20/Brightdesk-Voice); implementation scope is tracked in [issue #5](https://github.com/conz20/Brightdesk-Voice/issues/5).
## CPAL forward-compatibility watch

See [CPAL 0.19 migration watch](CPAL-0.19-MIGRATION-WATCH.md) for the inspected upstream development snapshot and API differences to review before any future dependency upgrade. This does not change Brightdesk's exact CPAL 0.18.2 implementation decision.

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
