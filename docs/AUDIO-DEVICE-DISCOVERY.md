# Audio device discovery and capture boundary

**Status:** provider-neutral device catalogue implemented in draft PR #11; the CPAL platform adapter, real microphone capture, and hardware verification are still outstanding. See the [device catalogue contract](DEVICE-CATALOG-CONTRACT.md) for the exact API and selection rules.

## Current contract

The `brightdesk-voice-audio` crate now exposes a validated `AudioDeviceCatalog`:

- `AudioDeviceId` holds an opaque platform identifier. The catalogue does not assume device names are unique or stable.
- `AudioDeviceDescriptor` records the display name and whether a device supports input, output, or both.
- `AudioDeviceCatalog` checks duplicate identifiers and verifies that declared default devices exist and support the correct direction.
- Input and output lists are separate. A duplex headset can appear in both.
- `DeviceSelection::SystemDefault` resolves the default device for that direction.
- `DeviceSelection::Device(id)` resolves only that exact ID. A missing or output-only microphone selection returns an error; it never silently changes to a different microphone.
- Device IDs must be refreshed against a new enumeration snapshot after device removal, host changes, or stream errors.

The catalogue is a data contract and selection validator. It does not enumerate operating-system devices or start a microphone by itself.

## CPAL 0.18.2 adapter mapping

The owner-approved backend direction is CPAL 0.18.2, pinned to upstream tag commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`.

The CPAL adapter should populate this catalogue using:

1. `cpal::default_host()` to obtain the platform's default host.
2. `HostTrait::input_devices()` and `HostTrait::output_devices()` to enumerate devices by direction.
3. `HostTrait::default_input_device()` and `default_output_device()` to capture the host's current defaults.
4. `DeviceTrait::id()` converted to its string representation as the opaque `AudioDeviceId`. CPAL documents the ID as host-qualified and intended to remain stable across runs/reboots where the backend can provide that guarantee.
5. `DeviceTrait::description()` for structured device metadata and the user-visible name.
6. `DeviceTrait::supported_input_configs()` and `default_input_config()` to query supported capture formats before opening a stream.

The CPAL API can report host/device errors, permission denial, an already busy device, unsupported formats, and device removal. Convert those into Brightdesk-owned typed errors. Do not use a panic, `expect`, or automatic device fallback for ordinary device failures.

The first desktop proof of concept uses CPAL's default Windows WASAPI, macOS CoreAudio, and Linux ALSA backends. Do not enable ASIO, JACK, PipeWire, PulseAudio, real-time scheduling, or browser/WebAssembly features without a separate measured requirement and review. Linux build machines need ALSA development files.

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

Draft PR #11 adds 17 deterministic catalogue tests for:

- input/output filtering and duplex devices;
- resolving the system default input and output;
- explicit input and output selection without fallback;
- rejecting output-only devices for microphone use and input-only devices for playback;
- duplicate and invalid identifiers;
- invalid default-device metadata;
- absent system defaults and wrong-direction default metadata;
- preservation of platform display names and opaque backend IDs;
- empty catalogs without guessed defaults.

These are written tests, not passing tests. The Rust runner has not executed them. Device enumeration, callback timing, permissions, and real hardware behavior cannot be established by these unit tests; they require platform-specific integration tests on Windows, macOS, and Linux.

## Remaining implementation gates

1. Add exact `cpal = "=0.18.2"` pin on a feature branch and regenerate the workspace Cargo.lock with Rust 1.99.1.
2. Review the complete target-specific and transitive dependency tree, build scripts, security advisories, licences, notices, and native system requirements.
3. Prove an offline build with network access blocked and the exact dependencies pre-provisioned.
4. Implement the CPAL catalogue adapter and stream callback using the bounded buffer.
5. Verify capture start/stop/cancel, permission denial, device busy/removal/reconnection, sample conversion, buffer overflow, and clean shutdown on each platform.
6. Record hardware, OS, device, configuration, latency, dropout, and resource-use evidence separately for Windows, macOS, and Linux.

No platform is supported and no dictation capability is customer-ready until its checks pass.
