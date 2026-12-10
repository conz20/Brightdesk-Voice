# Audio device discovery and capture boundary

**Status:** provider-neutral device catalogue, capture-session lifecycle, callback-ingestion boundary and recognition-worker foundation are implemented on `main`. The CPAL platform adapter, real microphone stream, and hardware verification are still outstanding. See the [device catalogue contract](DEVICE-CATALOG-CONTRACT.md) for the exact API and selection rules.

## Current contract

The `brightdesk-voice-audio` crate now exposes a validated `AudioDeviceCatalog`:

- `AudioDeviceId` holds an opaque platform identifier. The catalogue does not assume device names are unique or stable.
- `AudioDeviceDescriptor` records the display name and whether a device supports input, output, or both.
- `AudioDeviceCatalog` checks duplicate identifiers and verifies that declared default devices exist and support the correct direction.
- Input and output lists are separate. A duplex headset can appear in both.
- `DeviceSelection::SystemDefault` resolves the default device for that direction.
- `DeviceSelection::Device(id)` resolves only that exact ID. A missing or output-only microphone selection returns an error; it never silently changes to a different microphone.
- Device IDs must be refreshed against a new enumeration snapshot after device removal, host changes, or stream errors.

The catalogue is a data contract and selection validator. It does not enumerate operating-system devices or start a microphone by itself. The mutex-backed buffer supports direct i16-to-f32 conversion and interleaved i16/f32 downmix to mono in preallocated storage. A separate `SpscSampleBuffer` offers a mutex-free, fixed-capacity ring with unique producer and consumer endpoints for the future microphone callback and recognition worker. Both paths reject non-finite f32 input, zero channels, and incomplete frames before publishing samples. The crate also exposes a streaming mono `LinearResampler` with an integer phase accumulator and linear interpolation. Downsampling applies an eighth-order Butterworth low-pass filter before interpolation; equal-rate conversion and upsampling do not use this filter. Filter response and real-time performance still need platform measurement. No live capture callback is connected yet.

## Capture-session lifecycle and callback ingestion

The audio crate now exposes a backend-neutral `CaptureSession` boundary. It keeps stream ownership and lifecycle separate from product UI and speech recognition:

- `CaptureConfig` records the actual input sample rate, channel count and selected PCM representation. Zero sample rates and zero channels are rejected before a backend is called.
- `CaptureSession::open` allocates and splits the bounded SPSC ring, then asks a `CaptureBackend` implementation to construct a paused input stream.
- `CaptureStreamControl` exposes explicit `play` and `pause`. The session does not start capture during construction.
- `start` is allowed once. `stop` pauses and releases the stream; `cancel` and dropping the session release it without persisting audio. Repeated stop/cancel calls are safe.
- The backend receives one producer endpoint and an `Arc<CaptureHealth>`. One `RecognitionWorker` owns the matching consumer endpoint on a separate worker thread. It drains bounded blocks, resamples to the recognizer's requested mono f32 format, and sends borrowed chunks to the validated local-recognition session. The worker is not a CPAL adapter and does not itself open a microphone or load a model. See [the recognition worker pipeline](RECOGNITION-WORKER.md).
- `ingest_interleaved_i16` and `ingest_interleaved_f32` downmix callback blocks to mono and publish directly into the SPSC ring. There is no temporary sample vector or wait for the worker.
- A full ring rejects the complete callback block and increments a content-free dropped-sample counter. Malformed frames and non-finite f32 values are rejected before publication.
- `CaptureHealth` records lifecycle state, the last normalized backend error, dropped-sample counts, and the content-free `xrun_count()` counter. Device-route changes, denied real-time scheduling, and Xruns are reported as degraded operation; `InvalidInput`, permission denial, device removal, device busy, unsupported configuration/operation, invalidation and host/resource failures are fatal.

The current callback ingestion API accepts interleaved F32 and I16 only. CPAL exposes additional formats; the first CPAL adapter must query supported input ranges and choose an explicit F32 or I16 format. It must return a typed unsupported-configuration result rather than silently reinterpret I24/I32/U16/F64 or DSD data. Additional sample converters can be added later with their own regression tests.

The capture-session tests now include 28 fake-backend integration tests and two capture-module unit tests. The coordinated `DictationSession` adds 11 fake-backend integration tests. Together they exercise state transitions, ring hand-off, terminal-state protection during stream destruction, fatal callbacks, and capture-before-recognition shutdown. They do not open a real microphone, invoke an operating-system permission prompt, or prove physical stream behavior. The CPAL implementation remains a separate step because the exact Cargo lockfile and Rust 1.100.1 build must be regenerated and verified together.

For CPAL 0.18.2 specifically, stream construction returns a paused stream and capture must explicitly call `StreamTrait::play()`. Its stream configuration is passed by value, and errors use the unified non-exhaustive `ErrorKind`; map every known kind plus a fallback. The current candidate implementation must use this API rather than older CPAL examples.

## Streaming sample-rate conversion

The resampler is a separate mono stage in brightdesk-voice-audio:

- Downmix interleaved input to mono first using the buffer's interleaved conversion methods.
- Create one LinearResampler per capture session with the device's actual input rate and the recognizer's requested rate.
- Use required_output_samples to determine the exact output capacity before calling process.
- Feed consecutive chunks to the same instance; the phase and previous sample are retained across chunk boundaries.
- Call finish on stop/cancel to complete the final output interval. A finished instance must be reset or replaced before a new session.
- Downsampling applies an eighth-order Butterworth low-pass filter before linear interpolation. This reduces content above the output Nyquist limit but does not, by itself, prove production recognition quality; test the response, CPU cost, and transient behavior on target hardware.

Twenty deterministic resampler tests are present on `main`, including downsampling alias attenuation and filter continuity across chunks. They remain unverified until the pinned Rust workflow runs.

## Capability probe boundary

The device crate now accepts `AudioDeviceProbe` records from a future platform adapter and constructs a catalog only when all probes are reliable:

- A confirmed unsupported direction is represented by `Ok(false)`; a failed capability query remains a typed `DeviceDiscoveryError`.
- A device that disappears, is permission-blocked, is busy, or produces an unclassified backend error invalidates the whole snapshot. The adapter must not turn these failures into a device with no microphone or speaker.
- Devices confirmed to support neither direction are excluded from the usable catalogue.
- Default input/output IDs are checked against the completed snapshot after all probes succeed.

For CPAL, `UnsupportedOperation` from a direction-specific supported-config query can mean that direction is absent and may be recorded as unsupported. `DeviceNotAvailable`, `PermissionDenied`, `DeviceBusy`, `HostUnavailable`, and `UnsupportedConfig` must remain errors. Re-enumerate after an invalidated snapshot rather than publishing partial results.

This is still backend-neutral code. It does not yet call CPAL or enumerate hardware.

## CPAL 0.18.2 adapter mapping

The owner-approved backend direction is CPAL 0.18.2, pinned to upstream tag commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`.

Use the API from that exact tag, not examples written for older CPAL releases:

1. Call `cpal::default_host()` to obtain the platform's default host.
2. Call `HostTrait::devices()` once to obtain one device-enumeration snapshot. Do not independently enumerate inputs and outputs and then concatenate those lists: a duplex device could be duplicated and the two scans could observe different device sets.
3. Call `HostTrait::default_input_device()` and `default_output_device()` to obtain the optional current defaults. `None` means that direction has no system default; it is not a reason to guess another device.
4. For each enumerated device, call `DeviceTrait::id()` and `DeviceTrait::description()`. Both return `Result`; a device can disconnect during enumeration. Convert the ID using its `Display` representation and retain it as an opaque Brightdesk ID. Use `DeviceDescription::name()` for the display name.
5. Determine input/output capability using `supported_input_configs()` and `supported_output_configs()`. These return `Result` values and expose disconnection, unsupported-operation, and unsupported-configuration errors. Do not rely solely on the convenience `supports_input()` / `supports_output()` methods when building the catalogue: CPAL implements those convenience methods with `is_ok_and`, which turns every configuration-query error into `false` and can make a disconnected device look like a device with no capability.
6. Obtain each default device's ID using the same fallible `DeviceTrait::id()` call. Validate that the resulting default IDs exist in the exact enumeration snapshot and support the relevant direction. If a device changes between enumeration and default lookup, discard the inconsistent snapshot and enumerate again; never substitute a different device.

CPAL `DeviceId` contains the host identity and a device-specific identifier. Its documentation says it should remain stable across runs, disconnections, and reboots where possible; Brightdesk must still treat it as opaque and re-resolve it against a fresh snapshot.

Map CPAL errors into Brightdesk-owned typed outcomes. In particular, distinguish host/backend failure, device disappearance, unsupported direction/configuration, permission denial, device busy, and stream invalidation. Do not use `unwrap`, `expect`, or automatic device fallback for ordinary device failures.

The v0.18.2 `ErrorKind` also distinguishes default-route changes and audio dropouts. Apply these rules:

| CPAL error kind | Brightdesk handling |
|---|---|
| `DeviceBusy` | Report that the selected device is busy. Keep the chosen ID; do not silently select another device. |
| `DeviceChanged` | This can occur when a stream built from the system default is automatically rerouted. Re-enumerate immediately, update the visible active-device state, and tell the user that the system route changed. |
| `DeviceNotAvailable` | Stop or invalidate the stream, refresh the catalogue, and retain the saved ID as unavailable. Require a new user choice rather than selecting a different microphone. |
| `HostUnavailable` | Report that the audio host/service is unavailable. Do not treat it as an empty device list. |
| `PermissionDenied` | Show the platform permission guidance. Do not retry in a loop or fall back to another input. |
| `UnsupportedConfig` / `UnsupportedOperation` | Reject the requested format or direction and show the supported options where available. |
| `StreamInvalidated` | Rebuild only after revalidating the same selected device and configuration against a fresh snapshot. |
| `Xrun` | Mark an audio discontinuity/dropout, increment the content-free `xrun_count()`, and keep the active stream in a visible degraded state. Do not log or retain affected samples. |
| `InvalidInput` | Treat an invalid stream argument or caller-supplied input parameter as fatal; report a generic configuration error and do not retry automatically. |
| `ResourceExhausted` | Stop capture safely and release resources; do not repeatedly restart. |
| `BackendError` or `Other` | Return a typed failure with a generic, non-sensitive message. Keep detailed platform text out of telemetry and customer content. |

CPAL documents that `DeviceChanged` is reported for streams created from the default device on backends that can follow it; a stream created from a specific device instead reports `DeviceNotAvailable` if that device disappears. This distinction must be reflected in the UI so a system-default route change is never invisible to the user.



## CPAL input-format selection and stream lifecycle

The first CPAL adapter must explicitly choose a format supported by the capture-ingestion code:

1. Query `DeviceTrait::supported_input_configs()` and preserve any error. Do not assume the device's default configuration uses an already-supported sample type.
2. Consider only ranges whose `sample_format()` is `SampleFormat::F32` or `SampleFormat::I16`. The capture module currently converts only those two formats. Do not reinterpret I24, I32, U16, F64, or DSD buffers as F32/I16.
3. Use the provider-neutral `select_input_capture_config` policy in `device.rs`: prefer 48 kHz, then 44.1 kHz; at the same rate choose F32 before I16 and then fewer channels. If neither standard rate is advertised, choose the lowest advertised minimum rate, again preferring F32 and fewer channels for equal-rate candidates. The CPAL adapter must still create the actual stream config through `try_with_sample_rate` or `try_with_standard_sample_rate`; do not call a panicking `with_sample_rate` outside a verified range.
4. Pass `SupportedStreamConfig::config()` by value to `DeviceTrait::build_input_stream::<f32>` or `build_input_stream::<i16>`. CPAL 0.18 changed stream configuration parameters from references to values.
5. Store the returned stream inside the capture session. Streams are paused after construction on every backend; call `StreamTrait::play()` only after the owner has established the active-capture UI state and the stream error callback is ready.
6. Implement `CaptureStreamControl` by forwarding to `StreamTrait::play()` and `pause()`. Keep the CPAL stream handle alive for the full session and drop it on stop/cancel.
7. In the CPAL error callback, inspect `error.kind()` and call `CaptureHealth::report_stream_error` with a Brightdesk-owned error category. The CPAL enum is non-exhaustive, so the adapter must retain a fallback mapping. `DeviceChanged`, `RealtimeDenied`, and `Xrun` are degraded notifications for an already-running stream; fatal categories must move it to `Failed`. Regardless of error classification, a `StreamTrait::play()` failure means capture never started: `CaptureSession::start()` releases the stream and makes the start attempt terminal (`Failed`), including when the returned error would be non-fatal in an asynchronous running-stream callback.

CPAL 0.18.2 changed its default sample-format ranking and now covers all supported sample-format variants. F32 remains highest, but I32/I24 can be chosen ahead of I16. Brightdesk therefore selects the stream format from the supported ranges rather than trusting `default_input_config()` to match the converter.

The backend-neutral `CaptureSession` and callback ingestion helpers are implemented on `main` and covered by 30 capture tests: 28 fake-backend integration tests, including three Xrun regressions, one fatal InvalidInput regression, and one failed-play terminal-state regression, plus two capture-module unit tests for preserving the first fatal error and saturating the Xrun counter. When the future CPAL adapter maps `ErrorKind::Xrun` to `CaptureStreamError::Xrun`, the capture layer increments the saturating, content-free `xrun_count()` counter and leaves active capture in a visible degraded state. `ErrorKind::InvalidInput` maps to the distinct fatal `CaptureStreamError::InvalidInput` value. Neither mapping requires a CPAL dependency in the capture core. The provider-neutral supported-input-range selector is implemented in `device.rs` and has eight regression tests for preferred rates, F32/I16 choice, channel count, minimum-rate fallback, and invalid/empty ranges. These tests do not call CPAL. The CPAL adapter itself is **not implemented yet**. No physical microphone has been opened, and no operating-system permission prompt, stream callback, or hardware route has been verified.

The exact v0.18.2 source references are:
- [HostTrait and DeviceTrait](https://github.com/RustAudio/cpal/blob/v0.18.2/src/traits.rs)
- [DeviceDescription and metadata accessors](https://github.com/RustAudio/cpal/blob/v0.18.2/src/device_description.rs)
- [Upstream enumerate example](https://github.com/RustAudio/cpal/blob/v0.18.2/examples/enumerate.rs)

The first desktop proof of concept uses CPAL's default Windows WASAPI, macOS CoreAudio, and Linux ALSA backends. Do not enable ASIO, JACK, PipeWire, PulseAudio, real-time scheduling, or browser/WebAssembly features without a separate measured requirement and review. Linux build machines need ALSA development files.

## SPSC hand-off for the capture callback

The audio crate provides a `SpscSampleBuffer` for the planned callback-to-worker boundary:

- Create one ring at the start of a capture session and split it into its unique producer and consumer endpoints.
- The CPAL input callback owns the producer. One worker owns the consumer and performs resampling and recognition outside the callback.
- Push operations publish only complete blocks. A full ring rejects the complete incoming block and increments a content-free rejected-sample counter; the callback must not retry by waiting.
- The ring uses atomic sample slots and acquire/release index publication. It does not take a mutex or allocate during push/pop.
- The endpoints are single-producer/single-consumer only. Do not clone them or share them among multiple capture or worker threads.

The ring is not connected to CPAL yet. It has not been benchmarked for callback duration, overrun rates, or target-platform atomic behavior, so it is a candidate capture hand-off primitive rather than a verified real-time implementation.

## Capture callback requirements

CPAL input streams are initially paused and start when `StreamTrait::play()` succeeds. The callback runs on a dedicated audio thread (or a platform-managed callback thread). It must remain bounded and content-private.

The callback may only:

- convert supported input samples into the Brightdesk audio buffer's chosen representation;
- copy into preallocated bounded storage using a non-waiting operation;
- update content-free atomic counters for dropped frames/chunks or stream health.

The callback must not:

- allocate or grow a vector;
- write files, logs, telemetry, or network requests;
- call the recognizer or product UI;
- acquire a blocking mutex or wait for another worker;
- retain the callback's borrowed sample slice beyond the callback lifetime.

If the bounded buffer is full or contended, drop the complete incoming block, increment a content-free counter, and let the worker detect the discontinuity. Never block the audio callback in an attempt to preserve every sample.

## Lifecycle and privacy

- Microphone access begins only after an explicit user action in the owning Brightdesk product.
- The product UI must visibly indicate active microphone capture and provide a stop/cancel control.
- Permission denial, no available input device, device busy, device removal, unsupported configuration, stream error, and default-device change need distinct recoverable outcomes.
- Stopping or cancelling drops the CPAL stream and releases callback resources. Repeated stop/cancel calls must be safe.
- Audio remains transient in bounded local memory. No automatic recording, file persistence, cloud inference, telemetry, or upload of audio/transcripts is permitted.
- On device removal or a device-changed event, mark the session interrupted and require a fresh enumeration. Do not silently change the user's selected microphone.

## Test coverage added

The `main` branch contains 23 deterministic device-catalogue and discovery tests for:

- input/output filtering and duplex devices;
- resolving the system default input and output;
- explicit input and output selection without fallback;
- rejecting output-only devices for microphone use and input-only devices for playback;
- duplicate and invalid identifiers;
- invalid default-device metadata;
- absent system defaults and wrong-direction default metadata;
- preservation of platform display names and opaque backend IDs;
- empty catalogs without guessed defaults;
- successful input/output capability probes;
- permission and device-disconnection failures preserved as typed errors;
- whole-snapshot rejection when a device disappears during enumeration;
- exclusion of devices confirmed to support neither direction.

These are written tests, not passing tests. The current `main` branch contains **163 audio-crate tests**: 31 bounded-buffer unit tests; 17 device-catalogue tests; six fail-closed discovery tests; 20 resampler tests; 13 SPSC tests (ten integration tests and three module-unit tests); 30 capture tests (28 fake-backend integration tests and two module-unit tests); eight supported-input-configuration tests; 14 recognition-worker tests (seven integration tests and seven module-unit tests); 11 coordinated dictation-session tests; and 13 speaking-rate tests. The separate recognition core adds 38 tests, for **201 written Rust tests across the workspace**. None has been compiled or executed successfully. Device enumeration, callback timing, permissions, CPAL stream behavior, real speech recognition, and hardware behavior still require platform-specific integration tests on Windows, macOS, and Linux. The eight input-configuration tests have been written but not compiled or executed.

## Remaining implementation gates

1. Add exact `cpal = "=0.18.2"` pin on a feature branch and regenerate the workspace Cargo.lock with Rust 1.100.1.
2. Review the complete target-specific and transitive dependency tree, build scripts, security advisories, licences, notices, and native system requirements.
3. Prove an offline build with network access blocked and the exact dependencies pre-provisioned.
4. Implement the CPAL catalogue adapter and stream callback using the `SpscProducer` endpoint; deliver samples to one recognition worker through the matching `SpscConsumer` endpoint.
5. Verify capture start/stop/cancel, permission denial, device busy/removal/reconnection, sample conversion, buffer overflow, and clean shutdown on each platform.
6. Record hardware, OS, device, configuration, latency, dropout, and resource-use evidence separately for Windows, macOS, and Linux.

No platform is supported and no dictation capability is customer-ready until its checks pass.
