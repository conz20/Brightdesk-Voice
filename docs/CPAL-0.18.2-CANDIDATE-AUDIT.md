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


The draft branch `feature/cpal-0182-microphone-adapter` now contains a CPAL 0.18.2 implementation of current-default-host device discovery, opaque ID selection, F32/I16 input stream construction, callback hand-off, and stream error mapping. This is not a completed dependency admission or platform verification: the `Cargo.lock` update has not yet been generated, the resolved transitive tree and full licence/security review remain open, and no physical device has been opened or tested. See [CPAL microphone adapter](CPAL-0.18.2-MICROPHONE-ADAPTER.md).

## Default-device handle and enumeration cross-check

CPAL exposes `HostTrait::default_input_device()` and `default_output_device()` separately from `HostTrait::devices()`. The exact v0.18.2 ALSA implementation makes the distinction explicit: its default methods construct a virtual `Device` for PCM ID `default`, while `devices()` delegates to an enumerator that combines ALSA hints and physical-device names. The adapter must not assume that a host's separately returned default handle is also yielded by its enumeration iterator.

The adapter now retrieves both default handles, includes any missing handle in the same short-lived device snapshot, and deduplicates by opaque `AudioDeviceId` before probing capabilities. The default is still exposed to Brightdesk only if that exact handle advertises a supported input/output direction; this does not silently select a different device.

The exact source references are [CPAL v0.18.2 ALSA host implementation](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/alsa/mod.rs) and [ALSA device enumerator](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/alsa/enumerate.rs). This is a source-derived robustness fix; only target-platform enumeration tests can prove each OS backend's actual runtime behavior.

## Direction-aware capability probes

CPAL's `DeviceTrait::supports_input()` and `supports_output()` default to calling the corresponding supported-configuration iterator. The exact ALSA backend overrides those methods using the device's stored direction metadata. CPAL's source comment explains why: opening an ALSA plugin that rejects a direction can fail without transactional cleanup and leave file descriptors open, causing later opens to fail with `EBUSY`.

The CPAL adapter is microphone-capture-only. It reads `DeviceDescription::direction()`, skips known output-only devices, and queries supported input configurations only. It does not call `supported_output_configs()` or probe speaker/playback capability at all. This matters for ALSA's virtual `default` handle, whose direction is `Unknown`: the adapter still probes the input direction so it can find the configured default microphone, but avoids the unnecessary second output open. Device-description errors are propagated as discovery errors instead of being converted into an empty device name.

The exact upstream evidence is in [CPAL v0.18.2 ALSA host source](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/alsa/mod.rs), [ALSA device enumerator](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/alsa/enumerate.rs), and [CPAL device description type](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/device_description.rs). The adapter test checks Input, Output, Duplex, and Unknown input-probe policy. Output probing is excluded by construction. This is source/test evidence only; no Linux hardware discovery or ALSA plugin behavior has run.

## Backend-specific system-default input semantics

A default-input handle is not interchangeable with an enumerated handle even when both report the same opaque device ID. CPAL exposes default-input handles separately from its device iterator, but the handle's behaviour after stream creation differs by platform.

- **Windows WASAPI:** CPAL represents default input as `DeviceHandle::DefaultInput`. Its `immdevice()` resolves the current capture endpoint, and its default-device monitor tracks subsequent default changes. An enumerated `Specific` handle is fixed to the selected endpoint.
- **macOS CoreAudio:** CPAL's `default_input_device()` reads `kAudioHardwarePropertyDefaultInputDevice` and constructs a `Device` containing that `AudioDeviceID`. Its input-stream implementation explicitly states that input is not automatically rerouted. The default handle is therefore bound to the ID read when it was created. (CoreAudio's special `is_default_output` flag and default-output monitor apply to output, not microphone input.)
- **Linux ALSA:** CPAL returns a virtual PCM device with ID `default`, described in its source as redirecting to the configured default. That alias is opened through ALSA when configurations/streams are requested; it is not the WASAPI-style endpoint monitor.

During discovery Brightdesk merges separately returned default handles into the short-lived device snapshot when their ID is absent from the enumeration iterator. It records the resulting default ID in the catalogue. When resolving `DeviceSelection::SystemDefault` configuration and again when constructing the capture backend, Brightdesk calls `HostTrait::default_input_device()` afresh and compares the returned ID with the snapshot ID. A changed ID produces `CpalDeviceError::DefaultDeviceChanged`; callers must rediscover rather than display or apply stale sample-rate/channel settings. The selected default ID is retained on the backend. Inside `build_input_stream`, the adapter queries `HostTrait::default_input_device()` once more, compares the newly returned ID with the expected configuration ID, and uses that fresh handle only when they still match. This host-level query matters on CoreAudio, where a Device handle's ID is a snapshot and does not change when the system default changes. A changed ID at stream construction returns `CaptureStreamError::DeviceChanged`; explicit `Device(id)` selection continues to use the exact enumerated handle.

Exact CPAL v0.18.2 source references: [WASAPI device implementation](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/wasapi/device.rs), [CoreAudio default-device enumeration](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/coreaudio/macos/enumerate.rs), [CoreAudio input-stream implementation](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/coreaudio/macos/device.rs), and [ALSA default device implementation](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/host/alsa/mod.rs). The tests exercise the selection/ID rules with fake handles; they do not replace Windows, macOS, or Linux route-change tests on hardware.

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

### Brightdesk admission gate — draft PR #30

The current microphone implementation is on `feature/cpal-0182-microphone-adapter` in [draft PR #30](https://github.com/conz20/Brightdesk-Voice/pull/30). That branch adds the exact `cpal = "=0.18.2"` dependency declaration, the `cpal_adapter.rs` implementation, its public module export, fourteen adapter unit tests (including separately returned default-device handle inclusion/deduplication, mono and stereo F32/I16 callback conversion, and malformed-frame rejection through the real capture ring), the hardware acceptance guide, and corresponding workflow/notice updates. It enumerates the current default host, merges missing default handles by opaque ID, selects advertised F32/I16 configurations, builds a paused stream, and forwards samples to the existing bounded SPSC ring.

The branch has since added atomic capture-health publication and an in-flight callback lease around both F32 and I16 ring-ingest paths. Stop, cancel, start-failure cleanup, failed-session cleanup, pause-failure cleanup, and implicit `Drop` cleanup wait for already-held ring-ingest leases before releasing the stream or allowing the worker to drain the ring. The lifecycle module has twelve written tests (two baseline plus ten PR #30 regression tests), including a round-trip check for every packed capture-error code and an implicit `Drop` cleanup barrier test; the adapter module has eighteen written tests, including backend-default versus explicit-device handle selection, stale-default checks before configuration, backend creation and stream construction, and direction-aware capability-probe regressions.

This remains source-level progress only. The adapter and tests have not been compiled or run, and no physical microphone has been opened. PR #30 remains a draft and unmerged; `main` does not contain the CPAL dependency or adapter.

The PR branch's `Cargo.lock` still contains only the two local Brightdesk workspace crates. It must be regenerated by Cargo using the pinned Rust 1.100.1 toolchain; it must not be hand-edited or fabricated. The current execution environment has no `cargo`, `rustc`, or `rustfmt`. Static review removed a duplicate `Duration`/`Instant` test import, added packed-error round-trip coverage for all fourteen `CaptureStreamError` codes and implicit-drop callback-drain coverage, merged separately returned default-input handles without duplicate IDs, documented CPAL's backend-specific default-input semantics (WASAPI monitor, CoreAudio ID snapshot, ALSA `default` alias), and made this microphone adapter input-only so unknown-direction ALSA default devices are not unnecessarily opened for playback probing. Stale-default checks run during configuration lookup, backend creation, and immediately before stream construction; the last check queries the host's current default handle rather than the stored handle ID. Source/test commit `a072e075a9d9ab665dd871185f935f78dd170a7e` triggered workflow [44476560442](https://github.com/conz20/Brightdesk-Voice/actions/runs/44476560442), pending with zero job records. The latest source/PR-head documentation commit has exact-head workflow [44476924046](https://github.com/conz20/Brightdesk-Voice/actions/runs/44476924046), also pending with zero job records and no status checks. The final host-level code update `e34779f3738963e14c85793cbb53fb9049fa41a9` has no separate workflow record returned. No workflow step has executed. The current environment has Node.js 22.16.0 and Git 2.47.3, but no `cargo`, `rustc`, or `rustfmt`. No formatting, compilation, adapter-test, full-suite, or Clippy pass is claimed.

**Decision:** keep PR #30 as the single CPAL implementation branch and leave dependency admission blocked until Cargo generates the exact workspace lockfile with Rust 1.100.1. Then inspect the complete Windows, macOS, and Linux dependency graphs and native build requirements, review every licence and security advisory, and prove a network-blocked build from pre-provisioned sources. PR #11 is closed without merging and is not the current implementation branch. This is a verification gate, not a rejection of the approved CPAL direction.

## Tagged API conformance cross-check — 19 November 2026

The adapter source was compared against the **exact CPAL `v0.18.2` tag**, resolved to commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`. This is a source/API inspection, not a compile result.

- `DeviceTrait` requires `Display` and exposes `id() -> Result<DeviceId, Error>`, `supported_input_configs()`, and `supported_output_configs()`. The tagged dynamic `Device` wrapper is `Clone` and implements `Display`, matching the adapter's device-handle cloning and `to_string()` usage.
- `DeviceTrait::build_input_stream<T>` accepts the borrowed sample-slice callback and error callback used by the adapter, requires the callback closures to be `Send + 'static`, and returns `Result<Stream, Error>`.
- CPAL documents newly built streams as paused. `StreamTrait::play()` and `pause()` use the same result shape handled by Brightdesk's lifecycle adapter.
- The tagged `ErrorKind` is non-exhaustive and contains the fourteen currently published variants: `DeviceBusy`, `DeviceChanged`, `DeviceNotAvailable`, `HostUnavailable`, `InvalidInput`, `PermissionDenied`, `RealtimeDenied`, `ResourceExhausted`, `StreamInvalidated`, `UnsupportedConfig`, `UnsupportedOperation`, `Xrun`, `BackendError`, and `Other`. The adapter maps each explicitly and retains a wildcard fallback to Brightdesk `Other`.

Exact tagged source references and fetched blob identities:

- [`src/traits.rs`](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/traits.rs) — blob `cb796efdbfc2882fa9d950d703650a40f9209bdd`
- [`src/error.rs`](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/error.rs) — blob `ffff4fb9c75d70ba2933d12e0574ff2c8dbebb3a`
- [`src/platform/mod.rs`](https://github.com/RustAudio/cpal/blob/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7/src/platform/mod.rs) — blob `eb6a482f66d70125794d1fcf6a806dcd438c2a9e`

No undocumented API, target-platform build behavior, dependency resolution, or real-device behavior is inferred from this source check. The locked dependency graph, Rust 1.100.1 build, platform-specific native checks, and microphone hardware tests remain outstanding.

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
