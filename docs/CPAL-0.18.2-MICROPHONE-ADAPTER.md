# CPAL 0.18.2 microphone adapter

**Status:** the CPAL 0.18.2 adapter is being ported from the validated PR #42 source branch onto current `main` in a new integration change. Prior exact-source validation is recorded in Brightdesk-Assets workflow [run #19](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787408828): Rust 1.100.1, lockfile, Linux build, formatting, 234 workspace tests and Clippy passed. This new current-main port still needs exact-head rerun. No physical microphone acceptance has run, and the adapter is not approved for customer use.

## Scope

The CPAL adapter connects the existing provider-neutral capture contracts to the operating system's current default CPAL host. It is shared Brightdesk-Voice engineering infrastructure, not an eleventh Brightdesk product.

The first adapter deliberately supports only CPAL `F32` and `I16` input sample formats. Other formats are not reinterpreted. A device whose advertised configurations contain no supported format is not offered as a Brightdesk capture input.

## Discovery and selection

`CpalDeviceSnapshot::enumerate_default_host()`:

1. Enumerates devices exposed by CPAL's current default host and separately retrieves the default input handle.
2. Adds the default input handle if its opaque ID is missing from the enumeration iterator, then deduplicates by ID.
3. Reads each candidate's structured device description and direction metadata.
4. Probes input configurations only. Known output-only devices are skipped; playback capability is not queried or advertised by this microphone adapter.
5. Keeps only input ranges that Brightdesk can ingest directly (`F32` or `I16`).
6. Creates the validated `AudioDeviceCatalog` snapshot with the resolved default input ID.
7. For `DeviceSelection::SystemDefault`, resolves CPAL's default-input handle again before returning its configuration, again before creating the capture backend, and once more inside `build_input_stream` immediately before CPAL opens the stream. The final check queries the host's current default rather than trusting the stored handle ID; a changed ID aborts the open with a device-changed error. Explicit `Device(id)` requests continue using the exact enumerated handle.

CPAL's default-input behaviour after a stream is opened depends on its platform backend. Windows WASAPI uses a dynamic default handle with a device-change monitor. macOS CoreAudio reads the current input device ID when the handle is created, and CPAL states that input streams do not automatically reroute. Linux ALSA uses its virtual `default` PCM alias, which redirects through the configured ALSA default when opened. Brightdesk does not promise identical automatic rerouting on all platforms; a new discovery snapshot is required after a route change when the backend reports or exposes one.

Known direction metadata matters on Linux: CPAL's ALSA backend warns that probing an unsupported direction can leave file descriptors behind on some failing ALSA plugins. This microphone adapter therefore never probes playback at all. Unknown input direction remains probeable so ALSA's virtual `default` device can still be checked for capture; this performs only the input-side probe and avoids a second, unnecessary output open.

The CPAL device ID is retained as an opaque `AudioDeviceId`. Persist only that ID if a product needs to remember an explicit device selection; do not persist CPAL device handles. Re-enumerate after a device removal or host change.

Use `DeviceSelection::SystemDefault` to select the system default represented by that snapshot, or `DeviceSelection::Device(id)` for an exact device. Explicit selection never silently falls back to another microphone. A missing or unsupported selected device returns a typed error.

Before opening capture, use `input_capture_config(selection)` to select a configuration from the device's advertised ranges. The selector prefers 48 kHz, then 44.1 kHz, otherwise the lowest advertised supported rate.

## Opening and controlling capture

A caller can connect the adapter to the existing session boundary:

```rust
use brightdesk_voice_audio::{
    capture::CaptureSession,
    cpal_adapter::CpalDeviceSnapshot,
    device::DeviceSelection,
};

let snapshot = CpalDeviceSnapshot::enumerate_default_host()?;
let selection = DeviceSelection::SystemDefault;
let config = snapshot.input_capture_config(&selection)?;
let backend = snapshot.capture_backend(&selection)?;
let (mut capture, consumer) = CaptureSession::open(&backend, config, 16_384)?;
capture.start()?;

// The consumer is handed to a recognition worker on a separate worker thread.
// Stop/cancel capture before finishing or clearing the worker.
capture.stop()?;
# let _ = consumer;
```

The stream is constructed paused. The caller must explicitly call `start()`. The existing capture lifecycle calls CPAL's `play()` and `pause()` through `CaptureStreamControl`. Stop, cancel, start-failure cleanup, and failed-session cleanup first close the capture state, wait for any ring-ingest lease already held by a sample callback to be released, and only then release the stream or let the worker drain the ring. This prevents a block that was already being published from racing the final drain.

The `DictationSession` can use the same `CpalCaptureBackend` directly once a real local recognizer is supplied. The current no-op and scripted recognizers are test support and do not perform speech recognition.

## Callback and privacy rules

The CPAL data callback only:

- checks the existing capture state;
- converts interleaved `I16` or `F32` samples to mono through the existing ingestion helper;
- writes a complete block to the preallocated SPSC ring; and
- updates content-free atomic counters/errors.

The callback claims a short-lived in-flight lease with atomic operations before checking the capture state and writing to the ring. It does not allocate a sample vector, acquire a blocking mutex, write files, access the network, log samples, run speech inference, persist audio, or store transcript text. If the ring is full, the complete callback block is rejected and the existing dropped-sample counter is updated. Invalid callback shape or non-finite `F32` samples fail the capture session with a content-free `InvalidInput` error. A callback that starts after the terminal state is rejected without publishing samples.

The error callback maps CPAL 0.18.2 error kinds into Brightdesk's stable capture error categories. Permission denial, busy devices, device loss, invalidated streams, unsupported configurations, resource exhaustion, and dropouts remain distinct. Unknown future CPAL error kinds fail closed as `Other`. Capture state, the latest error, and the first failure reason are published together in one `AtomicU32` compare-exchange snapshot. Both malformed-sample handling and backend-error handling avoid a spin lock, so a racing non-fatal notification cannot overwrite a newer terminal callback failure.

Microphone capture remains explicit and stoppable. This adapter does not create a background microphone session or upload audio.

## Dependency and verification status

- The audio crate manifest pins `cpal = "=0.18.2"` with default features disabled.
- CPAL's tag `v0.18.2` resolves to `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7` and declares Apache-2.0.
- The current-main integration branch contains a Cargo-generated `Cargo.lock` resolution for CPAL 0.18.2, produced with Cargo 1.100.1. Never hand-edit or fabricate the lockfile.
- The exact dependency tree, target-specific native libraries, licence texts, security advisories, build scripts, and offline vendor/cache build must be reviewed before dependency admission is complete.
- CPAL 0.18.2 selects CoreAudio on macOS, WASAPI on Windows, and ALSA on Linux. `default-features = false` disables optional CPAL features; it does not remove these target-specific backends. Linux builds require ALSA development files: `libasound2-dev` on Debian/Ubuntu or `alsa-lib-devel` on Fedora. The exact target dependency graph still needs to be resolved and locked by Cargo. See the [CPAL candidate audit](CPAL-0.18.2-CANDIDATE-AUDIT.md).
- The exact PR #42 source head passed [Brightdesk-Assets workflow run #19](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787408828) using standard GitHub-hosted `ubuntu-latest`, Rust/Cargo 1.100.1 and Linux ALSA development headers. That public validation harness did not use private Voice Actions compute or a self-hosted runner. The current-main port uses the same adapter/capture source; its own exact-head rerun remains required. A successful Linux CI run does not prove Windows/macOS/Linux microphone hardware acceptance.
- The adapter unit tests are included in the validated workspace suite. The coverage includes CPAL stream/discovery error mapping, default-device inclusion/deduplication, backend-default versus explicit-handle selection, stale-default rejection, direction-aware capability probing, F32/I16 callback conversion, invalid/incomplete PCM, overflow, late callbacks after stop, and simulated capture-to-recognition-worker handoff. The no-op recognizer is test support only and does not perform speech recognition.
- The capture lifecycle and concurrency regression tests are included in the same successful 234-test workspace run. They cover atomic error publication, packed error-code round trips, callback-lease draining through stop/cancel/drop, pause-failure shutdown, late XRUN handling and preservation of the first fatal failure.
- Exact-source GitHub-hosted verification passed on 11 December 2026; see run #19 above. Earlier failed runs were used to identify and correct the CPAL sample-rate API mismatch, terminal error diagnostics and Clippy cleanup. They are superseded by the final passing run.
- No physical microphone permission, device enumeration, capture, unplug/reconnect, or shutdown test has run on Windows, macOS, or Linux.

## Required next verification

For each target operating system and architecture, use a real test microphone and record the exact device, OS build, architecture, CPAL dependency resolution, and test result.

1. Enumerate default and non-default input devices, including devices that expose unsupported formats only.
2. Verify permission allowed and permission denied behavior.
3. Open a selected `F32` or `I16` stream and prove callbacks deliver samples into the bounded ring; do not retain or record the audio.
4. Verify unsupported configurations are rejected without silently selecting another device.
5. Exercise start, stop, cancel, repeated shutdown, no-device, device-busy, unplug, reconnect, default-route changes, and stream errors.
6. Force ring overflow and confirm complete-block rejection and content-free counters.
7. Confirm no audio or transcript content appears in logs or persistent files.
8. Measure callback duration, CPU use, dropouts, and shutdown behavior on target hardware.
9. Repeat with an offline recognizer only after its native libraries and model resources have separately passed provenance, licensing, security, offline-build, and quality gates.

Passing fake-backend tests or compiling the adapter does not replace physical-device acceptance. Do not claim operating-system support until the relevant hardware checks pass.
