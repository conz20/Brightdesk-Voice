//! CPAL 0.18.2 adapter for local input-device discovery and microphone capture.
//!
//! The device snapshot is short-lived: re-enumerate after device removal or a
//! host change, then resolve the user's explicit selection against that fresh
//! snapshot. The capture callback claims a short-lived atomic lease, downmixes,
//! and hands off bounded PCM to the preallocated SPSC ring. It performs no
//! allocation, blocking lock, logging, file/network I/O, or recognition inference.

use crate::capture::{
    ingest_interleaved_f32, ingest_interleaved_i16, CaptureBackend, CaptureConfig, CaptureHealth,
    CaptureIngestError, CaptureStreamControl, CaptureStreamError, InputSampleFormat,
};
use crate::device::{
    select_input_capture_config, AudioDeviceCatalog, AudioDeviceId, AudioDeviceProbe,
    DeviceDiscoveryError, DeviceSelection, DeviceSelectionError, InputConfigRange,
    InputConfigSelectionError,
};
use crate::spsc::SpscProducer;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{DeviceDirection, ErrorKind, SampleFormat, StreamConfig};
use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

/// Failure while enumerating or selecting a CPAL input device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpalDeviceError {
    /// The operating-system audio host or device catalogue could not be read.
    Discovery(DeviceDiscoveryError),
    /// The selected device is not present in the current discovery snapshot.
    Selection(DeviceSelectionError),
    /// The selected device has no usable F32 or I16 input configuration.
    InputConfiguration(InputConfigSelectionError),
    /// The selected catalogue entry had no matching CPAL device handle.
    DeviceHandleUnavailable,
    /// The operating system's default input changed after this snapshot was created.
    DefaultDeviceChanged,
}

impl fmt::Display for CpalDeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discovery(error) => write!(f, "audio device discovery failed: {error}"),
            Self::Selection(error) => write!(f, "audio device selection failed: {error}"),
            Self::InputConfiguration(error) => {
                write!(f, "audio input configuration selection failed: {error}")
            }
            Self::DeviceHandleUnavailable => {
                f.write_str("selected audio device handle is no longer available")
            }
            Self::DefaultDeviceChanged => {
                f.write_str("system default microphone changed; refresh the audio device snapshot")
            }
        }
    }
}

impl Error for CpalDeviceError {}

/// One device from a single CPAL host-enumeration snapshot.
struct EnumeratedDevice {
    id: AudioDeviceId,
    device: cpal::Device,
    input_ranges: Vec<InputConfigRange>,
}

/// A validated, short-lived snapshot of the operating system's default CPAL
/// host and its audio devices.
///
/// The snapshot keeps CPAL device handles alongside the provider-neutral
/// catalogue. Do not persist this object or its handles: create a new snapshot
/// after device changes and keep only the opaque device ID in user settings.
pub struct CpalDeviceSnapshot {
    catalogue: AudioDeviceCatalog,
    devices: Vec<EnumeratedDevice>,
}

impl CpalDeviceSnapshot {
    /// Enumerates devices exposed by CPAL's current default host.
    ///
    /// Only input-capable devices are exposed; playback-only capabilities are
    /// deliberately not probed by this microphone adapter.
    /// Permission, host, device-removal, and other probe failures invalidate
    /// the snapshot rather than being mistaken for missing capabilities.
    pub fn enumerate_default_host() -> Result<Self, CpalDeviceError> {
        let host = cpal::default_host();
        let default_input_device = host.default_input_device();
        let default_input_id = default_input_device
            .as_ref()
            .map(audio_device_id)
            .transpose()?;

        let mut devices = host
            .devices()
            .map_err(|error| CpalDeviceError::Discovery(map_discovery_error(error.kind())))?
            .collect::<Vec<_>>();
        append_unseen_defaults(&mut devices, default_input_device, audio_device_id)?;

        let mut enumerated = Vec::new();
        let mut probes = Vec::new();
        let mut busy_input_skipped = false;

        for device in devices {
            let id = audio_device_id(&device)?;
            let description = device
                .description()
                .map_err(|error| CpalDeviceError::Discovery(map_discovery_error(error.kind())))?;
            let name = description.name().to_owned();
            let direction = description.direction();

            // CPAL's ALSA backend documents failed opens for unsupported
            // directions as potentially leaking file descriptors. This is a
            // microphone-only adapter, so never probe playback. Known output-
            // only devices are skipped; Unknown is probed for input because
            // ALSA's virtual "default" handle cannot expose direction until
            // the requested capture direction is opened.
            let input_ranges = if should_probe_input(direction) {
                match supported_input_ranges(&device) {
                    Ok(ranges) => ranges,
                    Err(error) if only_affects_one_device(&error) => {
                        busy_input_skipped |= matches!(
                            error,
                            CpalDeviceError::Discovery(DeviceDiscoveryError::DeviceBusy)
                        );
                        Vec::new()
                    }
                    Err(error) => return Err(error),
                }
            } else {
                Vec::new()
            };

            probes.push(AudioDeviceProbe::new(
                id.clone(),
                name,
                Ok(!input_ranges.is_empty()),
                Ok(false),
            ));
            enumerated.push(EnumeratedDevice {
                id,
                device,
                input_ranges,
            });
        }

        // Say that the microphone is in use, rather than that there is none.
        if busy_input_skipped && enumerated.iter().all(|entry| entry.input_ranges.is_empty()) {
            return Err(CpalDeviceError::Discovery(DeviceDiscoveryError::DeviceBusy));
        }

        // A default can be returned separately from host.devices(). The
        // missing default handles were added to this snapshot above, and are
        // exposed only when their freshly probed direction is usable. No
        // silent fallback to a different device is made.
        let default_input = default_input_id.filter(|id| {
            enumerated
                .iter()
                .any(|entry| entry.id == *id && !entry.input_ranges.is_empty())
        });

        let catalogue = AudioDeviceCatalog::from_probes(probes, default_input, None)
            .map_err(CpalDeviceError::Discovery)?;

        Ok(Self {
            catalogue,
            devices: enumerated,
        })
    }

    /// Returns the provider-neutral catalogue for this discovery snapshot.
    pub fn catalogue(&self) -> &AudioDeviceCatalog {
        &self.catalogue
    }

    /// Selects a supported capture configuration without opening the stream.
    pub fn input_capture_config(
        &self,
        selection: &DeviceSelection,
    ) -> Result<CaptureConfig, CpalDeviceError> {
        let entry = self.selected_input(selection)?;
        select_input_capture_config(&entry.input_ranges)
            .map_err(CpalDeviceError::InputConfiguration)
    }

    /// Creates a backend for the exact selected microphone.
    ///
    /// Explicit selections never fall back to the system default. The returned
    /// backend can be passed to `CaptureSession::open` or `DictationSession::open`.
    pub fn capture_backend(
        &self,
        selection: &DeviceSelection,
    ) -> Result<CpalCaptureBackend, CpalDeviceError> {
        let entry = self.selected_input(selection)?;
        let current_default = match selection {
            DeviceSelection::SystemDefault => Some(resolve_current_default_input(&entry.id)?),
            DeviceSelection::Device(_) => None,
        };
        let device = select_capture_handle(selection, &entry.device, current_default.as_ref())
            .ok_or(CpalDeviceError::DeviceHandleUnavailable)?;
        let expected_default_input_id =
            matches!(selection, DeviceSelection::SystemDefault).then(|| entry.id.clone());
        Ok(CpalCaptureBackend {
            device,
            expected_default_input_id,
        })
    }

    fn selected_input(
        &self,
        selection: &DeviceSelection,
    ) -> Result<&EnumeratedDevice, CpalDeviceError> {
        let descriptor = self
            .catalogue
            .select_input_device(selection)
            .map_err(CpalDeviceError::Selection)?;

        if matches!(selection, DeviceSelection::SystemDefault) {
            // Resolve a fresh handle instead of trusting a snapshot-time handle:
            // CoreAudio returns a device ID captured at lookup time, while WASAPI
            // provides a special dynamic-default handle. This makes the stale
            // snapshot check work correctly across both backend styles.
            let _current_default = resolve_current_default_input(descriptor.id())?;
        }

        self.devices
            .iter()
            .find(|entry| entry.id == *descriptor.id())
            .ok_or(CpalDeviceError::DeviceHandleUnavailable)
    }
}

/// CPAL-backed microphone stream builder for one explicitly selected device.
#[derive(Clone)]
pub struct CpalCaptureBackend {
    device: cpal::Device,
    expected_default_input_id: Option<AudioDeviceId>,
}

impl CpalCaptureBackend {
    /// Returns the operating-system name of the selected input device.
    pub fn device_name(&self) -> String {
        self.device.to_string()
    }
}

impl CaptureBackend for CpalCaptureBackend {
    type Stream = cpal::Stream;

    /// Builds a paused CPAL input stream and transfers the unique SPSC producer
    /// into its callback. The callback only converts/downmixes and performs
    /// bounded atomic ring hand-off work.
    fn build_input_stream(
        &self,
        config: CaptureConfig,
        mut producer: SpscProducer,
        health: Arc<CaptureHealth>,
    ) -> Result<Self::Stream, CaptureStreamError> {
        if config.sample_rate_hz == 0 || config.channel_count == 0 {
            return Err(CaptureStreamError::InvalidInput);
        }

        // A WASAPI default handle can follow a system route change while the
        // backend object is waiting to be opened. Recheck at the last point
        // before CPAL builds the stream so an old endpoint's config is not
        // silently applied to a replacement microphone.
        let current_default = if self.expected_default_input_id.is_some() {
            // Query the host again rather than reading the stored handle's ID:
            // CoreAudio default-input handles hold a snapshot ID, while WASAPI
            // handles can be dynamic. A fresh host lookup catches a route change
            // on both backend styles and returns the handle checked below.
            let current_default = cpal::default_host()
                .default_input_device()
                .ok_or(CaptureStreamError::DeviceChanged)?;
            let current_cpal_id = current_default
                .id()
                .map_err(|error| map_cpal_error(error.kind()))?;
            let current_id = AudioDeviceId::new(current_cpal_id.to_string())
                .map_err(|_| CaptureStreamError::InvalidInput)?;
            Some((current_default, current_id))
        } else {
            None
        };
        let device = resolve_stream_capture_device(
            &self.device,
            self.expected_default_input_id.as_ref(),
            current_default.as_ref().map(|(device, id)| (id, device)),
        )?;

        let stream_config = StreamConfig {
            channels: config.channel_count,
            sample_rate: config.sample_rate_hz,
            buffer_size: cpal::BufferSize::Default,
        };
        let channel_count = usize::from(config.channel_count);

        match config.sample_format {
            InputSampleFormat::F32 => {
                let callback_health = Arc::clone(&health);
                let error_health = Arc::clone(&health);
                device
                    .build_input_stream::<f32, _, _>(
                        stream_config,
                        move |samples, _callback_info| {
                            let result = ingest_interleaved_f32(
                                &mut producer,
                                &callback_health,
                                samples,
                                channel_count,
                            );
                            handle_ingest_result(result, &callback_health);
                        },
                        move |error| {
                            error_health.report_stream_error(map_cpal_error(error.kind()));
                        },
                        None,
                    )
                    .map_err(|error| map_cpal_error(error.kind()))
            }
            InputSampleFormat::I16 => {
                let callback_health = Arc::clone(&health);
                let error_health = Arc::clone(&health);
                device
                    .build_input_stream::<i16, _, _>(
                        stream_config,
                        move |samples, _callback_info| {
                            let result = ingest_interleaved_i16(
                                &mut producer,
                                &callback_health,
                                samples,
                                channel_count,
                            );
                            handle_ingest_result(result, &callback_health);
                        },
                        move |error| {
                            error_health.report_stream_error(map_cpal_error(error.kind()));
                        },
                        None,
                    )
                    .map_err(|error| map_cpal_error(error.kind()))
            }
        }
    }
}

impl CaptureStreamControl for cpal::Stream {
    fn play(&self) -> Result<(), CaptureStreamError> {
        StreamTrait::play(self).map_err(|error| map_cpal_error(error.kind()))
    }

    fn pause(&self) -> Result<(), CaptureStreamError> {
        StreamTrait::pause(self).map_err(|error| map_cpal_error(error.kind()))
    }
}

fn handle_ingest_result(result: Result<(), CaptureIngestError>, health: &CaptureHealth) {
    match result {
        Ok(()) | Err(CaptureIngestError::Full { .. }) | Err(CaptureIngestError::NotRunning(_)) => {
            // Full blocks have already been counted by the bounded ingest
            // helper. A late callback during shutdown is intentionally ignored.
        }
        Err(_) => health.report_callback_input_error(),
    }
}

/// Refuses to apply a stale system-default configuration to a different live endpoint.
fn ensure_default_input_matches_snapshot(
    snapshot_id: &AudioDeviceId,
    current_id: &AudioDeviceId,
) -> Result<(), CpalDeviceError> {
    if snapshot_id == current_id {
        Ok(())
    } else {
        Err(CpalDeviceError::DefaultDeviceChanged)
    }
}

/// Rejects a system-default handle that changed after its configuration was chosen.
fn ensure_backend_default_unchanged(
    expected_id: &AudioDeviceId,
    current_id: &AudioDeviceId,
) -> Result<(), CaptureStreamError> {
    if expected_id == current_id {
        Ok(())
    } else {
        Err(CaptureStreamError::DeviceChanged)
    }
}

/// Selects the exact device handle used for the final stream build. System-default
/// capture must use the same freshly validated handle for every sample format;
/// explicit device IDs retain their original enumerated handle.
fn resolve_stream_capture_device<T: Clone>(
    stored_device: &T,
    expected_default_id: Option<&AudioDeviceId>,
    current_default: Option<(&AudioDeviceId, &T)>,
) -> Result<T, CaptureStreamError> {
    match expected_default_id {
        None => Ok(stored_device.clone()),
        Some(expected_id) => {
            let (current_id, current_device) =
                current_default.ok_or(CaptureStreamError::DeviceChanged)?;
            ensure_backend_default_unchanged(expected_id, current_id)?;
            Ok(current_device.clone())
        }
    }
}

/// Returns whether input capability probing is appropriate for the description.
/// Known output-only devices are never opened as capture devices. Unknown remains
/// probeable because some backends (including ALSA's default PCM) cannot describe
/// direction without opening the requested stream direction.
fn should_probe_input(direction: DeviceDirection) -> bool {
    match direction {
        DeviceDirection::Input | DeviceDirection::Duplex | DeviceDirection::Unknown => true,
        DeviceDirection::Output => false,
        _ => true,
    }
}

/// Resolves the backend's current default input and rejects a stale catalogue
/// snapshot. This is needed because CPAL backends do not all represent default
/// input handles the same way: WASAPI is dynamic; CoreAudio snapshots an ID.
fn resolve_current_default_input(
    snapshot_id: &AudioDeviceId,
) -> Result<cpal::Device, CpalDeviceError> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or(CpalDeviceError::DefaultDeviceChanged)?;
    let current_id = audio_device_id(&device)?;
    ensure_default_input_matches_snapshot(snapshot_id, &current_id)?;
    Ok(device)
}

/// Chooses the freshly resolved CPAL default-input handle for a system-default
/// request. Its rerouting behavior remains CPAL-backend-specific; explicit
/// device IDs always use the exact enumerated handle.
fn select_capture_handle<T: Clone>(
    selection: &DeviceSelection,
    enumerated_device: &T,
    default_input_handle: Option<&T>,
) -> Option<T> {
    match selection {
        DeviceSelection::SystemDefault => default_input_handle.cloned(),
        DeviceSelection::Device(_) => Some(enumerated_device.clone()),
    }
}

/// Adds backend default handles that were not included in the enumeration
/// iterator. CPAL does not guarantee that a default handle is also present in
/// that iterator; IDs keep the merged snapshot free of duplicate descriptors.
fn append_unseen_defaults<T>(
    devices: &mut Vec<T>,
    defaults: impl IntoIterator<Item = T>,
    device_id: impl Fn(&T) -> Result<AudioDeviceId, CpalDeviceError>,
) -> Result<(), CpalDeviceError> {
    let mut known_ids = HashSet::with_capacity(devices.len() + 2);
    for device in devices.iter() {
        known_ids.insert(device_id(device)?);
    }

    for default in defaults {
        let id = device_id(&default)?;
        if known_ids.insert(id) {
            devices.push(default);
        }
    }

    Ok(())
}

fn audio_device_id(device: &cpal::Device) -> Result<AudioDeviceId, CpalDeviceError> {
    let id = device
        .id()
        .map_err(|error| CpalDeviceError::Discovery(map_discovery_error(error.kind())))?;
    AudioDeviceId::new(id.to_string())
        .map_err(|error| CpalDeviceError::Discovery(DeviceDiscoveryError::InvalidCatalog(error)))
}

fn supported_input_ranges(device: &cpal::Device) -> Result<Vec<InputConfigRange>, CpalDeviceError> {
    let configurations = match device.supported_input_configs() {
        Ok(configurations) => configurations,
        Err(error) => {
            if classify_capability_error(error.kind()) == Ok(false) {
                return Ok(Vec::new());
            }
            return Err(CpalDeviceError::Discovery(map_discovery_error(
                error.kind(),
            )));
        }
    };

    let mut ranges = Vec::new();
    for range in configurations {
        let Some(sample_format) = usable_sample_format(range.sample_format()) else {
            continue;
        };
        let input_range = InputConfigRange::new(
            range.min_sample_rate(),
            range.max_sample_rate(),
            range.channels(),
            sample_format,
        )
        .map_err(|_| CpalDeviceError::Discovery(DeviceDiscoveryError::UnsupportedConfiguration))?;
        ranges.push(input_range);
    }

    Ok(ranges)
}

fn usable_sample_format(sample_format: SampleFormat) -> Option<InputSampleFormat> {
    match sample_format {
        SampleFormat::F32 => Some(InputSampleFormat::F32),
        SampleFormat::I16 => Some(InputSampleFormat::I16),
        _ => None,
    }
}

fn classify_capability_error(kind: ErrorKind) -> Result<bool, DeviceDiscoveryError> {
    match kind {
        ErrorKind::UnsupportedOperation => Ok(false),
        _ => Err(map_discovery_error(kind)),
    }
}

fn map_discovery_error(kind: ErrorKind) -> DeviceDiscoveryError {
    match kind {
        ErrorKind::HostUnavailable => DeviceDiscoveryError::HostUnavailable,
        ErrorKind::DeviceNotAvailable | ErrorKind::DeviceChanged => {
            DeviceDiscoveryError::DeviceNotAvailable
        }
        ErrorKind::PermissionDenied => DeviceDiscoveryError::PermissionDenied,
        ErrorKind::DeviceBusy => DeviceDiscoveryError::DeviceBusy,
        ErrorKind::UnsupportedConfig | ErrorKind::InvalidInput => {
            DeviceDiscoveryError::UnsupportedConfiguration
        }
        ErrorKind::UnsupportedOperation
        | ErrorKind::RealtimeDenied
        | ErrorKind::ResourceExhausted
        | ErrorKind::StreamInvalidated
        | ErrorKind::Xrun
        | ErrorKind::BackendError
        | ErrorKind::Other => DeviceDiscoveryError::BackendFailure,
        _ => DeviceDiscoveryError::BackendFailure,
    }
}

/// Maps CPAL's unified v0.18 error type into Brightdesk's stable, content-free
/// capture error category. The wildcard is required because CPAL marks this
/// enum non-exhaustive.
/// Whether a failed probe says nothing about the other devices.
///
/// ALSA lists virtual devices that cannot be opened, and another program can hold one
/// microphone. Neither may hide the rest. A permission or audio-service failure applies
/// to every device, so it still fails the whole listing.
fn only_affects_one_device(error: &CpalDeviceError) -> bool {
    matches!(
        error,
        CpalDeviceError::Discovery(
            DeviceDiscoveryError::DeviceNotAvailable
                | DeviceDiscoveryError::DeviceBusy
                | DeviceDiscoveryError::UnsupportedConfiguration
                | DeviceDiscoveryError::BackendFailure
        )
    )
}

fn map_cpal_error(kind: ErrorKind) -> CaptureStreamError {
    match kind {
        ErrorKind::DeviceBusy => CaptureStreamError::DeviceBusy,
        ErrorKind::DeviceChanged => CaptureStreamError::DeviceChanged,
        ErrorKind::DeviceNotAvailable => CaptureStreamError::DeviceNotAvailable,
        ErrorKind::HostUnavailable => CaptureStreamError::HostUnavailable,
        ErrorKind::InvalidInput => CaptureStreamError::InvalidInput,
        ErrorKind::PermissionDenied => CaptureStreamError::PermissionDenied,
        ErrorKind::RealtimeDenied => CaptureStreamError::RealtimeDenied,
        ErrorKind::ResourceExhausted => CaptureStreamError::ResourceExhausted,
        ErrorKind::StreamInvalidated => CaptureStreamError::StreamInvalidated,
        ErrorKind::UnsupportedConfig => CaptureStreamError::UnsupportedConfiguration,
        ErrorKind::UnsupportedOperation => CaptureStreamError::UnsupportedOperation,
        ErrorKind::Xrun => CaptureStreamError::Xrun,
        ErrorKind::BackendError => CaptureStreamError::BackendFailure,
        ErrorKind::Other => CaptureStreamError::Other,
        _ => CaptureStreamError::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        append_unseen_defaults, classify_capability_error, ensure_backend_default_unchanged,
        ensure_default_input_matches_snapshot, handle_ingest_result, ingest_interleaved_f32,
        ingest_interleaved_i16, map_cpal_error, map_discovery_error, resolve_stream_capture_device,
        select_capture_handle, should_probe_input, usable_sample_format,
    };
    use crate::capture::{
        CaptureBackend, CaptureConfig, CaptureHealth, CaptureIngestError, CaptureSession,
        CaptureState, CaptureStreamControl, CaptureStreamError, InputSampleFormat,
    };
    use crate::device::{AudioDeviceId, DeviceDiscoveryError, DeviceSelection};
    use crate::dictation::DictationSession;
    use crate::spsc::SpscProducer;
    use brightdesk_voice_core::{
        testing::NoopRecognizer, AudioFormat, Confidence, LanguageSelection, LanguageTag,
        PcmSampleFormat, RecognitionMode, RecognitionRequest, RecognizerCapabilities,
    };
    use cpal::{DeviceDirection, ErrorKind, SampleFormat};
    use std::sync::Arc;

    #[test]
    fn separately_returned_default_devices_are_included_without_duplicates() {
        #[derive(Clone)]
        struct FakeDevice {
            id: AudioDeviceId,
        }

        let mut devices = vec![FakeDevice {
            id: AudioDeviceId::new("listed-microphone").unwrap(),
        }];
        let defaults = vec![
            FakeDevice {
                id: AudioDeviceId::new("listed-microphone").unwrap(),
            },
            FakeDevice {
                id: AudioDeviceId::new("separate-system-default").unwrap(),
            },
            FakeDevice {
                id: AudioDeviceId::new("separate-system-default").unwrap(),
            },
        ];

        append_unseen_defaults(&mut devices, defaults, |device| Ok(device.id.clone())).unwrap();

        let ids: Vec<_> = devices.iter().map(|device| device.id.as_str()).collect();
        assert_eq!(ids, vec!["listed-microphone", "separate-system-default"]);
    }

    #[test]
    fn stream_build_rejects_default_endpoint_change_after_backend_creation() {
        let snapshot_id = AudioDeviceId::new("original-default").unwrap();
        let unchanged_id = AudioDeviceId::new("original-default").unwrap();
        let replacement_id = AudioDeviceId::new("replacement-default").unwrap();

        assert_eq!(
            ensure_backend_default_unchanged(&snapshot_id, &unchanged_id),
            Ok(())
        );
        assert_eq!(
            ensure_backend_default_unchanged(&snapshot_id, &replacement_id),
            Err(CaptureStreamError::DeviceChanged)
        );
    }

    #[test]
    fn system_default_configuration_is_rejected_after_default_endpoint_changes() {
        let snapshot_id = AudioDeviceId::new("original-default").unwrap();
        let unchanged_id = AudioDeviceId::new("original-default").unwrap();
        let changed_id = AudioDeviceId::new("replacement-default").unwrap();

        assert_eq!(
            ensure_default_input_matches_snapshot(&snapshot_id, &unchanged_id),
            Ok(())
        );
        assert_eq!(
            ensure_default_input_matches_snapshot(&snapshot_id, &changed_id),
            Err(super::CpalDeviceError::DefaultDeviceChanged)
        );
    }

    #[test]
    fn both_sample_formats_use_the_freshly_validated_default_handle() {
        #[derive(Clone, Debug, PartialEq, Eq)]
        struct FakeDevice(&'static str);

        let stored = FakeDevice("snapshot-handle");
        let expected_id = AudioDeviceId::new("default-device").unwrap();
        let current_id = AudioDeviceId::new("default-device").unwrap();
        let fresh = FakeDevice("fresh-default-handle");

        let resolved =
            resolve_stream_capture_device(&stored, Some(&expected_id), Some((&current_id, &fresh)))
                .unwrap();

        // build_input_stream selects this one resolved handle before branching
        // between F32 and I16, so both format paths receive the same fresh handle.
        assert_eq!(resolved, fresh);
    }

    #[test]
    fn stream_capture_rejects_changed_or_missing_default_and_preserves_explicit_handle() {
        #[derive(Clone, Debug, PartialEq, Eq)]
        struct FakeDevice(&'static str);

        let stored = FakeDevice("snapshot-handle");
        let expected_id = AudioDeviceId::new("original-default").unwrap();
        let changed_id = AudioDeviceId::new("replacement-default").unwrap();
        let replacement = FakeDevice("replacement-handle");

        assert_eq!(
            resolve_stream_capture_device(
                &stored,
                Some(&expected_id),
                Some((&changed_id, &replacement)),
            ),
            Err(CaptureStreamError::DeviceChanged)
        );
        assert_eq!(
            resolve_stream_capture_device::<FakeDevice>(&stored, Some(&expected_id), None),
            Err(CaptureStreamError::DeviceChanged)
        );
        assert_eq!(
            resolve_stream_capture_device(&stored, None, Some((&changed_id, &replacement))),
            Ok(stored.clone())
        );
    }

    #[test]
    fn microphone_discovery_skips_known_output_only_devices_and_never_probes_playback() {
        assert!(should_probe_input(DeviceDirection::Input));
        assert!(should_probe_input(DeviceDirection::Duplex));
        assert!(should_probe_input(DeviceDirection::Unknown));
        assert!(!should_probe_input(DeviceDirection::Output));
    }

    #[test]
    fn system_default_uses_fresh_backend_handle_but_explicit_selection_stays_exact() {
        #[derive(Clone, Debug, PartialEq, Eq)]
        struct FakeDevice {
            id: &'static str,
            handle_kind: &'static str,
        }

        let enumerated = FakeDevice {
            id: "same-endpoint-id",
            handle_kind: "enumerated-specific",
        };
        let fresh_default = FakeDevice {
            id: "same-endpoint-id",
            handle_kind: "fresh-system-default",
        };

        assert_eq!(
            select_capture_handle(
                &DeviceSelection::SystemDefault,
                &enumerated,
                Some(&fresh_default),
            ),
            Some(fresh_default.clone())
        );
        assert_eq!(
            select_capture_handle(
                &DeviceSelection::Device(AudioDeviceId::new("same-endpoint-id").unwrap()),
                &enumerated,
                Some(&fresh_default),
            ),
            Some(enumerated.clone())
        );
        assert_eq!(
            select_capture_handle::<FakeDevice>(&DeviceSelection::SystemDefault, &enumerated, None,),
            None
        );
    }

    #[test]
    fn maps_every_cpal_stream_error_to_a_content_free_brightdesk_error() {
        let cases = [
            (ErrorKind::DeviceBusy, CaptureStreamError::DeviceBusy),
            (ErrorKind::DeviceChanged, CaptureStreamError::DeviceChanged),
            (
                ErrorKind::DeviceNotAvailable,
                CaptureStreamError::DeviceNotAvailable,
            ),
            (
                ErrorKind::HostUnavailable,
                CaptureStreamError::HostUnavailable,
            ),
            (ErrorKind::InvalidInput, CaptureStreamError::InvalidInput),
            (
                ErrorKind::PermissionDenied,
                CaptureStreamError::PermissionDenied,
            ),
            (
                ErrorKind::RealtimeDenied,
                CaptureStreamError::RealtimeDenied,
            ),
            (
                ErrorKind::ResourceExhausted,
                CaptureStreamError::ResourceExhausted,
            ),
            (
                ErrorKind::StreamInvalidated,
                CaptureStreamError::StreamInvalidated,
            ),
            (
                ErrorKind::UnsupportedConfig,
                CaptureStreamError::UnsupportedConfiguration,
            ),
            (
                ErrorKind::UnsupportedOperation,
                CaptureStreamError::UnsupportedOperation,
            ),
            (ErrorKind::Xrun, CaptureStreamError::Xrun),
            (ErrorKind::BackendError, CaptureStreamError::BackendFailure),
            (ErrorKind::Other, CaptureStreamError::Other),
        ];

        for (cpal_error, brightdesk_error) in cases {
            assert_eq!(map_cpal_error(cpal_error), brightdesk_error);
        }
    }

    #[test]
    fn treats_unsupported_input_direction_as_a_capability_not_a_failed_scan() {
        assert_eq!(
            classify_capability_error(ErrorKind::UnsupportedOperation),
            Ok(false)
        );
        assert_eq!(
            classify_capability_error(ErrorKind::PermissionDenied),
            Err(DeviceDiscoveryError::PermissionDenied)
        );
        assert_eq!(
            classify_capability_error(ErrorKind::DeviceNotAvailable),
            Err(DeviceDiscoveryError::DeviceNotAvailable)
        );
    }

    #[test]
    fn one_unusable_device_does_not_hide_the_others_but_a_permission_failure_does() {
        for error in [
            DeviceDiscoveryError::DeviceNotAvailable,
            DeviceDiscoveryError::DeviceBusy,
            DeviceDiscoveryError::UnsupportedConfiguration,
            DeviceDiscoveryError::BackendFailure,
        ] {
            assert!(super::only_affects_one_device(
                &super::CpalDeviceError::Discovery(error)
            ));
        }
        for error in [
            DeviceDiscoveryError::PermissionDenied,
            DeviceDiscoveryError::HostUnavailable,
        ] {
            assert!(!super::only_affects_one_device(
                &super::CpalDeviceError::Discovery(error)
            ));
        }
    }

    #[test]
    fn maps_every_published_cpal_error_to_a_conservative_discovery_error() {
        let cases = [
            (ErrorKind::DeviceBusy, DeviceDiscoveryError::DeviceBusy),
            (
                ErrorKind::DeviceChanged,
                DeviceDiscoveryError::DeviceNotAvailable,
            ),
            (
                ErrorKind::DeviceNotAvailable,
                DeviceDiscoveryError::DeviceNotAvailable,
            ),
            (
                ErrorKind::HostUnavailable,
                DeviceDiscoveryError::HostUnavailable,
            ),
            (
                ErrorKind::InvalidInput,
                DeviceDiscoveryError::UnsupportedConfiguration,
            ),
            (
                ErrorKind::PermissionDenied,
                DeviceDiscoveryError::PermissionDenied,
            ),
            (
                ErrorKind::RealtimeDenied,
                DeviceDiscoveryError::BackendFailure,
            ),
            (
                ErrorKind::ResourceExhausted,
                DeviceDiscoveryError::BackendFailure,
            ),
            (
                ErrorKind::StreamInvalidated,
                DeviceDiscoveryError::BackendFailure,
            ),
            (
                ErrorKind::UnsupportedConfig,
                DeviceDiscoveryError::UnsupportedConfiguration,
            ),
            (
                ErrorKind::UnsupportedOperation,
                DeviceDiscoveryError::BackendFailure,
            ),
            (ErrorKind::Xrun, DeviceDiscoveryError::BackendFailure),
            (
                ErrorKind::BackendError,
                DeviceDiscoveryError::BackendFailure,
            ),
            (ErrorKind::Other, DeviceDiscoveryError::BackendFailure),
        ];

        for (cpal_error, brightdesk_error) in cases {
            assert_eq!(map_discovery_error(cpal_error), brightdesk_error);
        }
    }

    #[test]
    fn accepts_only_sample_formats_the_bounded_ingest_callback_can_convert() {
        assert_eq!(
            usable_sample_format(SampleFormat::F32),
            Some(InputSampleFormat::F32)
        );
        assert_eq!(
            usable_sample_format(SampleFormat::I16),
            Some(InputSampleFormat::I16)
        );

        for unsupported in [
            SampleFormat::I8,
            SampleFormat::I24,
            SampleFormat::U16,
            SampleFormat::F64,
        ] {
            assert_eq!(usable_sample_format(unsupported), None);
        }
    }
    struct TestStream;

    impl CaptureStreamControl for TestStream {
        fn play(&self) -> Result<(), CaptureStreamError> {
            Ok(())
        }

        fn pause(&self) -> Result<(), CaptureStreamError> {
            Ok(())
        }
    }

    #[derive(Clone)]
    struct TestBackend {
        producer: Arc<std::sync::Mutex<Option<SpscProducer>>>,
    }

    impl TestBackend {
        fn new() -> Self {
            Self {
                producer: Arc::new(std::sync::Mutex::new(None)),
            }
        }

        // This is a test-only callback driver. The production CPAL callback
        // owns SpscProducer directly and does not acquire this test mutex.
        fn emit_f32(
            &self,
            health: &CaptureHealth,
            samples: &[f32],
            channel_count: usize,
        ) -> Result<(), CaptureIngestError> {
            let mut producer = self.producer.lock().expect("test producer lock");
            let producer = producer.as_mut().expect("capture producer installed");
            ingest_interleaved_f32(producer, health, samples, channel_count)
        }

        fn emit_i16(
            &self,
            health: &CaptureHealth,
            samples: &[i16],
            channel_count: usize,
        ) -> Result<(), CaptureIngestError> {
            let mut producer = self.producer.lock().expect("test producer lock");
            let producer = producer.as_mut().expect("capture producer installed");
            ingest_interleaved_i16(producer, health, samples, channel_count)
        }
    }

    impl CaptureBackend for TestBackend {
        type Stream = TestStream;

        fn build_input_stream(
            &self,
            _config: CaptureConfig,
            producer: SpscProducer,
            _health: Arc<CaptureHealth>,
        ) -> Result<Self::Stream, CaptureStreamError> {
            *self.producer.lock().expect("test producer lock") = Some(producer);
            Ok(TestStream)
        }
    }

    fn open_test_capture(
        ring_capacity_samples: usize,
        sample_format: InputSampleFormat,
    ) -> (
        CaptureSession<TestStream>,
        crate::spsc::SpscConsumer,
        TestBackend,
    ) {
        open_test_capture_with_channels(ring_capacity_samples, sample_format, 1)
    }

    fn open_test_capture_with_channels(
        ring_capacity_samples: usize,
        sample_format: InputSampleFormat,
        channel_count: u16,
    ) -> (
        CaptureSession<TestStream>,
        crate::spsc::SpscConsumer,
        TestBackend,
    ) {
        let backend = TestBackend::new();
        let (capture, consumer) = CaptureSession::open(
            &backend,
            CaptureConfig {
                sample_rate_hz: 48_000,
                channel_count,
                sample_format,
            },
            ring_capacity_samples,
        )
        .unwrap();
        (capture, consumer, backend)
    }

    #[test]
    fn callback_samples_reach_the_same_ring_consumed_by_the_worker() {
        let (mut capture, mut consumer, backend) = open_test_capture(8, InputSampleFormat::F32);
        capture.start().unwrap();

        let result = backend.emit_f32(capture.health(), &[0.25, -0.5, 0.75], 1);
        assert_eq!(result, Ok(()));

        let mut output = [0.0; 3];
        assert_eq!(consumer.try_pop(&mut output), 3);
        assert_eq!(output, [0.25, -0.5, 0.75]);
    }

    #[test]
    fn i16_callback_samples_reach_the_worker_ring_as_normalized_f32() {
        let (mut capture, mut consumer, backend) = open_test_capture(8, InputSampleFormat::I16);
        capture.start().unwrap();

        let result = backend.emit_i16(capture.health(), &[i16::MIN, 0, i16::MAX], 1);
        assert_eq!(result, Ok(()));

        let mut output = [0.0; 3];
        assert_eq!(consumer.try_pop(&mut output), 3);
        assert_eq!(output, [-1.0, 0.0, 32_767.0 / 32_768.0]);
    }

    #[test]
    fn stereo_f32_callback_is_downmixed_to_mono_before_ring_publication() {
        let (mut capture, mut consumer, backend) =
            open_test_capture_with_channels(8, InputSampleFormat::F32, 2);
        capture.start().unwrap();

        assert_eq!(
            backend.emit_f32(capture.health(), &[0.25, 0.75, -0.5, 0.5], 2),
            Ok(())
        );

        let mut output = [0.0; 2];
        assert_eq!(consumer.try_pop(&mut output), 2);
        assert_eq!(output, [0.5, 0.0]);
    }

    #[test]
    fn stereo_i16_callback_is_normalized_and_downmixed_to_mono() {
        let (mut capture, mut consumer, backend) =
            open_test_capture_with_channels(8, InputSampleFormat::I16, 2);
        capture.start().unwrap();

        assert_eq!(
            backend.emit_i16(capture.health(), &[i16::MIN, i16::MAX, 0, 16_384], 2,),
            Ok(())
        );

        let mut output = [0.0; 2];
        assert_eq!(consumer.try_pop(&mut output), 2);
        assert_eq!(output, [-1.0 / 65_536.0, 0.25]);
    }

    #[test]
    fn ring_overflow_is_counted_without_failing_the_active_capture() {
        let (mut capture, mut consumer, backend) = open_test_capture(1, InputSampleFormat::F32);
        capture.start().unwrap();

        let health = capture.health();
        let result = backend.emit_f32(health, &[0.25, 0.5], 1);

        assert_eq!(
            result,
            Err(CaptureIngestError::Full {
                requested: 2,
                available: 1,
            })
        );
        handle_ingest_result(result, health);

        assert_eq!(health.state(), CaptureState::Running);
        assert_eq!(health.dropped_samples(), 2);
        assert_eq!(health.last_error(), None);

        let mut output = [0.0; 1];
        assert_eq!(consumer.try_pop(&mut output), 0);
    }

    #[test]
    fn incomplete_interleaved_frames_fail_capture_without_reaching_the_worker_ring() {
        let (mut capture, mut consumer, backend) =
            open_test_capture_with_channels(8, InputSampleFormat::F32, 2);
        capture.start().unwrap();

        let health = capture.health();
        let result = backend.emit_f32(health, &[0.25, -0.5, 0.75], 2);
        assert_eq!(
            result,
            Err(CaptureIngestError::IncompleteFrame {
                sample_count: 3,
                channel_count: 2,
            })
        );
        handle_ingest_result(result, health);

        let mut output = [0.0; 2];
        assert_eq!(consumer.try_pop(&mut output), 0);
        assert_eq!(health.state(), CaptureState::Failed);
        assert_eq!(
            health.failure_error(),
            Some(CaptureStreamError::InvalidInput)
        );
    }

    #[test]
    fn invalid_float_samples_fail_capture_without_exposing_sample_contents() {
        let (mut capture, _consumer, backend) = open_test_capture(8, InputSampleFormat::F32);
        capture.start().unwrap();

        let health = capture.health();
        let result = backend.emit_f32(health, &[f32::NAN], 1);
        assert_eq!(
            result,
            Err(CaptureIngestError::NonFiniteSample { index: 0 })
        );
        handle_ingest_result(result, health);

        assert_eq!(health.state(), CaptureState::Failed);
        assert_eq!(
            health.failure_error(),
            Some(CaptureStreamError::InvalidInput)
        );
    }

    #[test]
    fn capture_audio_reaches_the_local_recognition_worker_contract() {
        let recognizer = NoopRecognizer::new(
            RecognizerCapabilities::new(
                "brightdesk.cpal-callback-test",
                "test-only",
                vec![LanguageTag::parse("en-AU").unwrap()],
                vec![RecognitionMode::Streaming],
                vec![PcmSampleFormat::F32],
                vec![16_000],
                vec![1],
                false,
                false,
                true,
            )
            .unwrap(),
        );
        let request = RecognitionRequest::new(
            AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
            RecognitionMode::Streaming,
            LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
            Confidence::ZERO,
            false,
        );

        let backend = TestBackend::new();
        let mut dictation = DictationSession::open(
            &backend,
            CaptureConfig {
                sample_rate_hz: 48_000,
                channel_count: 1,
                sample_format: InputSampleFormat::F32,
            },
            1_024,
            request,
            &recognizer,
            512,
        )
        .unwrap();

        dictation.start().unwrap();
        let samples = [0.125_f32; 480];
        assert_eq!(
            backend.emit_f32(dictation.capture_health(), &samples, 1),
            Ok(())
        );

        let batch = dictation.process_next().unwrap();
        assert_eq!(batch.input_samples(), samples.len());
        assert!(recognizer.stats().chunks_received() > 0);
        assert!(recognizer.stats().frames_received() > 0);

        let finalization = dictation.finish().unwrap();
        assert!(finalization.segments().is_empty());
        assert_eq!(recognizer.stats().sessions_started(), 1);
        assert_eq!(recognizer.stats().sessions_finished(), 1);
        assert_eq!(recognizer.stats().sessions_cancelled(), 0);
    }

    #[test]
    fn callbacks_arriving_after_stop_do_not_turn_a_stopped_capture_into_a_failure() {
        let (mut capture, _consumer, backend) = open_test_capture(8, InputSampleFormat::F32);
        capture.start().unwrap();
        capture.stop().unwrap();

        let health = capture.health();
        let result = backend.emit_f32(health, &[0.25], 1);

        assert_eq!(
            result,
            Err(CaptureIngestError::NotRunning(CaptureState::Stopped))
        );
        handle_ingest_result(result, health);

        assert_eq!(health.state(), CaptureState::Stopped);
        assert_eq!(health.last_error(), None);
    }
}
