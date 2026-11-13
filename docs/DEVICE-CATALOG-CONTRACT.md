# Audio device catalogue contract

**Status:** provider-neutral data, capability-probe and selection contracts; direct platform enumeration is not implemented here.

## Purpose

The device catalogue separates the operating system's device information from Brightdesk's selection rules. A platform adapter will supply a fresh list of devices and the operating system's current default input/output IDs. The catalogue validates that snapshot before products or the audio pipeline use it.

This keeps CPAL-specific handles out of the shared selection API and gives the engine one consistent way to report missing, duplicated, or directionally incompatible devices.

## Data model

- `AudioDeviceId` is an opaque backend identifier. It is not a display name and must not be rewritten, case-folded, or trimmed after validation.
- `AudioDeviceDescriptor` retains the operating-system display name exactly as supplied and records whether the device supports input, output, or both.
- A descriptor must have a non-empty ID, a non-empty display name, and at least one supported direction.
- `AudioDeviceCatalog` represents one enumeration snapshot. Duplicate IDs are rejected. Any declared default ID must exist in that snapshot and support the matching direction.
- `DeviceSelection::SystemDefault` asks for the default of the requested direction.
- `DeviceSelection::Device(id)` asks for that exact backend ID.

## Capability probing and snapshot validity

A platform adapter supplies each device through `AudioDeviceProbe` before a catalog is constructed:

- The probe carries the opaque ID and display name plus independent input and output capability results.
- `Ok(true)` means the backend confirmed that direction is supported.
- `Ok(false)` means the backend successfully confirmed that direction is unsupported.
- An error means the capability could not be determined. It must never be converted to `false`.
- A device with both directions confirmed unsupported is excluded from the usable catalogue.
- Any probe error invalidates the entire discovery snapshot. Do not return a partial catalogue that could hide a disconnected or permission-blocked device.
- Default IDs are validated only after every probe succeeds, against the completed snapshot.

`DeviceDiscoveryError` preserves the main recoverable failure categories: host unavailable, device unavailable, permission denied, device busy, unsupported configuration, backend failure, and catalogue inconsistency.

For CPAL, the adapter may translate `supported_input_configs()` or `supported_output_configs()` returning `UnsupportedOperation` into a confirmed unsupported direction. All other errors remain typed failures. In particular, `DeviceNotAvailable`, `PermissionDenied`, `DeviceBusy`, `HostUnavailable`, and `UnsupportedConfig` must not be converted into an unsupported-direction flag.

## Selection rules

1. Input selection can resolve only to a device with input capability.
2. Output selection can resolve only to a device with output capability.
3. A missing system default returns a typed unavailable error. The catalogue does not guess from the first enumerated device.
4. An explicitly selected ID that is absent from the latest snapshot returns `DeviceNotFound`.
5. An explicit device with the wrong direction returns a typed direction error.
6. An explicit selection never silently falls back to the system default or another device.
7. Rebuild the catalogue after device-added/removed notifications or a stream failure. Resolve the saved explicit ID against the new snapshot; report that it is unavailable rather than changing the user's choice.

Device names are for display only. They must never be treated as stable identity because two devices can share a name or a name can change.

## Verification

The Rust integration tests cover:

- Input/output filtering and duplex devices.
- System-default input and output selection.
- Missing default input/output devices.
- Missing explicit IDs, with no silent fallback.
- Input-only/output-only direction mismatches.
- Duplicate backend IDs.
- Missing or wrong-direction default IDs.
- Empty IDs, empty names, and descriptors with neither direction.
- Preservation of display names and opaque identifiers.
- Successful and failed input/output capability probes, including permission denial and mid-enumeration device removal.
- Exclusion of devices confirmed to support neither direction.

These tests exercise only the provider-neutral catalogue. They do not prove that CPAL or any operating system can enumerate hardware.

## Explicit non-goals and remaining work

This module does not:

- Call CPAL or any other platform library.
- Enumerate physical devices or receive hot-plug notifications.
- Open microphone or playback streams.
- Request or manage OS microphone permissions.
- Query platform-supported sample-rate/format ranges; the provider-neutral selector chooses from caller-supplied F32/I16 ranges, but CPAL enumeration and actual stream-config creation are not implemented here.
- Perform audio conversion/resampling.
- Capture, persist, log, or transmit audio.

The next platform increment must add the exact CPAL 0.18.2 dependency only after its locked direct/transitive dependency review and offline-build evidence are ready. It must enumerate one combined device snapshot, preserve fallible ID/description/capability queries, map confirmed unsupported-direction results separately from real errors, and reject an inconsistent snapshot in full. Map only CPAL F32/I16 ranges into `InputConfigRange`, use `select_input_capture_config` for deterministic selection, then create the actual stream configuration through CPAL's checked rate-selection API. It must test default-device semantics and device removal behavior on Windows, macOS, and Linux, and keep the audio callback bounded and free of inference, logging, filesystem, or network work.
