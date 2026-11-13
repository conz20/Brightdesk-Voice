//! Provider-neutral audio-device discovery and selection types.
//!
//! A platform backend populates this catalog from the operating system. Device
//! IDs are opaque backend identifiers; callers must re-enumerate after device
//! removal or host changes rather than assuming an ID remains available.

use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use crate::capture::{CaptureConfig, InputSampleFormat};


/// One input sample-format/rate range reported by a platform audio backend.
///
/// Platform adapters should create ranges only for sample formats Brightdesk
/// can ingest directly. For CPAL, that currently means F32 and I16; all other
/// sample formats must be excluded rather than reinterpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputConfigRange {
    minimum_sample_rate_hz: u32,
    maximum_sample_rate_hz: u32,
    channel_count: u16,
    sample_format: InputSampleFormat,
}

impl InputConfigRange {
    /// Creates one validated input configuration range.
    pub fn new(
        minimum_sample_rate_hz: u32,
        maximum_sample_rate_hz: u32,
        channel_count: u16,
        sample_format: InputSampleFormat,
    ) -> Result<Self, InputConfigSelectionError> {
        if minimum_sample_rate_hz == 0
            || maximum_sample_rate_hz < minimum_sample_rate_hz
            || channel_count == 0
        {
            return Err(InputConfigSelectionError::InvalidRange);
        }

        Ok(Self {
            minimum_sample_rate_hz,
            maximum_sample_rate_hz,
            channel_count,
            sample_format,
        })
    }

    /// Minimum sample rate guaranteed by this backend-advertised range.
    pub const fn minimum_sample_rate_hz(&self) -> u32 {
        self.minimum_sample_rate_hz
    }

    /// Maximum sample rate guaranteed by this backend-advertised range.
    pub const fn maximum_sample_rate_hz(&self) -> u32 {
        self.maximum_sample_rate_hz
    }

    /// Number of interleaved channels in this range.
    pub const fn channel_count(&self) -> u16 {
        self.channel_count
    }

    /// Sample representation accepted by Brightdesk's capture callback.
    pub const fn sample_format(&self) -> InputSampleFormat {
        self.sample_format
    }

    const fn contains(self, sample_rate_hz: u32) -> bool {
        sample_rate_hz >= self.minimum_sample_rate_hz
            && sample_rate_hz <= self.maximum_sample_rate_hz
    }

    const fn format_priority(self) -> u8 {
        match self.sample_format {
            InputSampleFormat::F32 => 0,
            InputSampleFormat::I16 => 1,
        }
    }
}

/// Why the supported input ranges could not produce a safe capture config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputConfigSelectionError {
    /// A range had a zero rate/channel count or an inverted rate interval.
    InvalidRange,
    /// No backend-advertised range could be used by Brightdesk's capture code.
    NoSupportedConfiguration,
}

impl fmt::Display for InputConfigSelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidRange => "audio input configuration range is invalid",
            Self::NoSupportedConfiguration => {
                "audio device exposes no supported input configuration"
            }
        })
    }
}

impl Error for InputConfigSelectionError {}

/// Selects a safe microphone input configuration from backend-advertised ranges.
///
/// Selection is deterministic and does not use the backend's default config:
/// 1. Prefer 48 kHz, then 44.1 kHz when an advertised range contains the rate.
/// 2. At the same rate, prefer F32, then I16, then fewer input channels.
/// 3. If neither standard rate is available, use the lowest advertised minimum
///    rate, preferring F32 and then fewer channels for equal-rate candidates.
///
/// The fallback minimum is guaranteed to be inside the backend-advertised
/// range. Platform adapters must still create the CPAL configuration through
/// its checked sample-rate API and pass the resulting stream config by value.
pub fn select_input_capture_config(
    ranges: &[InputConfigRange],
) -> Result<CaptureConfig, InputConfigSelectionError> {
    if ranges.is_empty() {
        return Err(InputConfigSelectionError::NoSupportedConfiguration);
    }

    for preferred_rate in [48_000, 44_100] {
        let selected = ranges
            .iter()
            .copied()
            .filter(|range| range.contains(preferred_rate))
            .min_by_key(|range| {
                (
                    range.format_priority(),
                    range.channel_count,
                    range.maximum_sample_rate_hz,
                )
            });

        if let Some(range) = selected {
            return Ok(CaptureConfig {
                sample_rate_hz: preferred_rate,
                channel_count: range.channel_count,
                sample_format: range.sample_format,
            });
        }
    }

    let selected = ranges
        .iter()
        .copied()
        .min_by_key(|range| {
            (
                range.minimum_sample_rate_hz,
                range.format_priority(),
                range.channel_count,
                range.maximum_sample_rate_hz,
            )
        })
        .ok_or(InputConfigSelectionError::NoSupportedConfiguration)?;

    Ok(CaptureConfig {
        sample_rate_hz: selected.minimum_sample_rate_hz,
        channel_count: selected.channel_count,
        sample_format: selected.sample_format,
    })
}

/// Opaque identifier returned by the selected platform audio backend.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AudioDeviceId(String);

impl AudioDeviceId {
    /// Creates an identifier, rejecting empty or whitespace-only values.
    pub fn new(value: impl Into<String>) -> Result<Self, DeviceCatalogError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(DeviceCatalogError::InvalidDeviceId);
        }
        Ok(Self(value))
    }

    /// Returns the backend's identifier without rewriting it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A local audio device and the directions it supports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceDescriptor {
    id: AudioDeviceId,
    name: String,
    supports_input: bool,
    supports_output: bool,
}

impl AudioDeviceDescriptor {
    /// Creates a device descriptor while preserving its display name exactly.
    pub fn new(
        id: AudioDeviceId,
        name: impl Into<String>,
        supports_input: bool,
        supports_output: bool,
    ) -> Result<Self, DeviceCatalogError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(DeviceCatalogError::InvalidDeviceName);
        }
        if !supports_input && !supports_output {
            return Err(DeviceCatalogError::NoSupportedDirection);
        }

        Ok(Self {
            id,
            name,
            supports_input,
            supports_output,
        })
    }

    /// Returns the opaque backend identifier.
    pub fn id(&self) -> &AudioDeviceId {
        &self.id
    }

    /// Returns the operating-system display name exactly as supplied.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether this device can provide microphone/input samples.
    pub const fn supports_input(&self) -> bool {
        self.supports_input
    }

    /// Whether this device can accept playback/output samples.
    pub const fn supports_output(&self) -> bool {
        self.supports_output
    }
}

/// Chooses the current system default or one explicitly selected device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceSelection {
    /// Use the operating system's current default for the requested direction.
    SystemDefault,
    /// Use this exact device ID; never silently fall back to another device.
    Device(AudioDeviceId),
}

/// Invalid device information or inconsistent default-device metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceCatalogError {
    /// A platform device identifier was empty or whitespace-only.
    InvalidDeviceId,
    /// A platform display name was empty or whitespace-only.
    InvalidDeviceName,
    /// A descriptor did not support input or output.
    NoSupportedDirection,
    /// Two descriptors returned the same backend device identifier.
    DuplicateDeviceId,
    /// A declared default device was not present in the enumerated catalog.
    DefaultDeviceNotFound,
    /// The declared default input does not support input.
    DefaultDeviceDoesNotSupportInput,
    /// The declared default output does not support output.
    DefaultDeviceDoesNotSupportOutput,
}

impl fmt::Display for DeviceCatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidDeviceId => "audio device identifier is empty",
            Self::InvalidDeviceName => "audio device name is empty",
            Self::NoSupportedDirection => "audio device supports neither input nor output",
            Self::DuplicateDeviceId => "audio backend returned duplicate device identifiers",
            Self::DefaultDeviceNotFound => "default audio device is missing from enumeration",
            Self::DefaultDeviceDoesNotSupportInput => {
                "default input device does not support audio input"
            }
            Self::DefaultDeviceDoesNotSupportOutput => {
                "default output device does not support audio output"
            }
        })
    }
}

impl Error for DeviceCatalogError {}

/// A requested device was not available for the requested direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceSelectionError {
    /// The operating system did not expose a default input device.
    DefaultInputUnavailable,
    /// The operating system did not expose a default output device.
    DefaultOutputUnavailable,
    /// The explicitly selected device is no longer in the latest catalog.
    DeviceNotFound,
    /// The explicitly selected device cannot provide input samples.
    DeviceDoesNotSupportInput,
    /// The explicitly selected device cannot accept output samples.
    DeviceDoesNotSupportOutput,
}

impl fmt::Display for DeviceSelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DefaultInputUnavailable => "no default audio input device is available",
            Self::DefaultOutputUnavailable => "no default audio output device is available",
            Self::DeviceNotFound => "selected audio device is not available",
            Self::DeviceDoesNotSupportInput => "selected audio device does not support input",
            Self::DeviceDoesNotSupportOutput => "selected audio device does not support output",
        })
    }
}

impl Error for DeviceSelectionError {}

/// A failure encountered while enumerating the host or probing one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceDiscoveryError {
    /// The operating-system audio host or service is unavailable.
    HostUnavailable,
    /// A device disappeared or became unavailable during discovery.
    DeviceNotAvailable,
    /// The operating system denied access to device metadata or capabilities.
    PermissionDenied,
    /// The device is temporarily busy and its capabilities could not be queried.
    DeviceBusy,
    /// The backend could not determine a supported stream configuration.
    UnsupportedConfiguration,
    /// The backend returned an otherwise unclassified error.
    BackendFailure,
    /// The completed discovery snapshot failed catalogue consistency checks.
    InvalidCatalog(DeviceCatalogError),
}

impl fmt::Display for DeviceDiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HostUnavailable => f.write_str("audio host is unavailable"),
            Self::DeviceNotAvailable => f.write_str("audio device is no longer available"),
            Self::PermissionDenied => {
                f.write_str("permission to inspect the audio device was denied")
            },
            Self::DeviceBusy => f.write_str("audio device is busy"),
            Self::UnsupportedConfiguration => {
                f.write_str("the audio backend could not determine a supported configuration")
            }
            Self::BackendFailure => f.write_str("audio backend discovery failed"),
            Self::InvalidCatalog(error) => write!(f, "invalid audio device catalog: {error}"),
        }
    }
}

impl Error for DeviceDiscoveryError {}

/// The result of probing one device returned by the platform enumerator.
///
/// Ok(false) means the backend successfully confirmed that a direction is
/// unsupported. Err(...) means the capability could not be determined.
/// Callers must not replace an error with false.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceProbe {
    id: AudioDeviceId,
    name: String,
    input_supported: Result<bool, DeviceDiscoveryError>,
    output_supported: Result<bool, DeviceDiscoveryError>,
}

impl AudioDeviceProbe {
    /// Creates one probe result from a platform device enumeration.
    pub fn new(
        id: AudioDeviceId,
        name: impl Into<String>,
        input_supported: Result<bool, DeviceDiscoveryError>,
        output_supported: Result<bool, DeviceDiscoveryError>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            input_supported,
            output_supported,
        }
    }
}

/// Validated snapshot of devices and the operating system's default selections.
///
/// Build a fresh catalog after device-added/removed notifications or a failed
/// stream. Explicit selections are resolved against that fresh snapshot. This
/// prevents accidental fallback to a different microphone when a selected
/// device has been disconnected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceCatalog {
    devices: Vec<AudioDeviceDescriptor>,
    default_input: Option<AudioDeviceId>,
    default_output: Option<AudioDeviceId>,
}

impl AudioDeviceCatalog {
    /// Builds a validated catalog from platform device capability probes.
    ///
    /// A successfully completed probe returning false means that direction
    /// is unsupported. Any probe error invalidates the complete snapshot so a
    /// permission failure or device removal cannot be mistaken for a missing
    /// capability. Devices supporting neither direction are excluded.
    pub fn from_probes(
        probes: Vec<AudioDeviceProbe>,
        default_input: Option<AudioDeviceId>,
        default_output: Option<AudioDeviceId>,
    ) -> Result<Self, DeviceDiscoveryError> {
        let mut devices = Vec::with_capacity(probes.len());

        for probe in probes {
            let supports_input = probe.input_supported?;
            let supports_output = probe.output_supported?;

            if !supports_input && !supports_output {
                continue;
            }

            let descriptor = AudioDeviceDescriptor::new(
                probe.id,
                probe.name,
                supports_input,
                supports_output,
            )
            .map_err(DeviceDiscoveryError::InvalidCatalog)?;

            devices.push(descriptor);
        }

        Self::new(devices, default_input, default_output)
            .map_err(DeviceDiscoveryError::InvalidCatalog)
    }

    /// Validates one enumeration snapshot and its optional default-device IDs.
    pub fn new(
        devices: Vec<AudioDeviceDescriptor>,
        default_input: Option<AudioDeviceId>,
        default_output: Option<AudioDeviceId>,
    ) -> Result<Self, DeviceCatalogError> {
        let mut seen = HashSet::with_capacity(devices.len());
        for device in &devices {
            if !seen.insert(device.id.as_str()) {
                return Err(DeviceCatalogError::DuplicateDeviceId);
            }
        }

        if let Some(id) = &default_input {
            let device = devices
                .iter()
                .find(|device| device.id == *id)
                .ok_or(DeviceCatalogError::DefaultDeviceNotFound)?;
            if !device.supports_input {
                return Err(DeviceCatalogError::DefaultDeviceDoesNotSupportInput);
            }
        }

        if let Some(id) = &default_output {
            let device = devices
                .iter()
                .find(|device| device.id == *id)
                .ok_or(DeviceCatalogError::DefaultDeviceNotFound)?;
            if !device.supports_output {
                return Err(DeviceCatalogError::DefaultDeviceDoesNotSupportOutput);
            }
        }

        Ok(Self {
            devices,
            default_input,
            default_output,
        })
    }

    /// Iterates over devices that support microphone/input capture.
    pub fn input_devices(&self) -> impl Iterator<Item = &AudioDeviceDescriptor> {
        self.devices.iter().filter(|device| device.supports_input)
    }

    /// Iterates over devices that support audio playback/output.
    pub fn output_devices(&self) -> impl Iterator<Item = &AudioDeviceDescriptor> {
        self.devices.iter().filter(|device| device.supports_output)
    }

    /// Returns the current default input device, when one is available.
    pub fn default_input_device(&self) -> Option<&AudioDeviceDescriptor> {
        let id = self.default_input.as_ref()?;
        self.devices.iter().find(|device| device.id == *id)
    }

    /// Returns the current default output device, when one is available.
    pub fn default_output_device(&self) -> Option<&AudioDeviceDescriptor> {
        let id = self.default_output.as_ref()?;
        self.devices.iter().find(|device| device.id == *id)
    }

    /// Resolves an input selection against this exact enumeration snapshot.
    ///
    /// An explicit selection never falls back to the system default.
    pub fn select_input_device(
        &self,
        selection: &DeviceSelection,
    ) -> Result<&AudioDeviceDescriptor, DeviceSelectionError> {
        let device = match selection {
            DeviceSelection::SystemDefault => self
                .default_input_device()
                .ok_or(DeviceSelectionError::DefaultInputUnavailable)?,
            DeviceSelection::Device(id) => self
                .devices
                .iter()
                .find(|device| device.id == *id)
                .ok_or(DeviceSelectionError::DeviceNotFound)?,
        };

        if !device.supports_input {
            return Err(DeviceSelectionError::DeviceDoesNotSupportInput);
        }
        Ok(device)
    }

    /// Resolves an output selection against this exact enumeration snapshot.
    ///
    /// An explicit selection never falls back to the system default.
    pub fn select_output_device(
        &self,
        selection: &DeviceSelection,
    ) -> Result<&AudioDeviceDescriptor, DeviceSelectionError> {
        let device = match selection {
            DeviceSelection::SystemDefault => self
                .default_output_device()
                .ok_or(DeviceSelectionError::DefaultOutputUnavailable)?,
            DeviceSelection::Device(id) => self
                .devices
                .iter()
                .find(|device| device.id == *id)
                .ok_or(DeviceSelectionError::DeviceNotFound)?,
        };

        if !device.supports_output {
            return Err(DeviceSelectionError::DeviceDoesNotSupportOutput);
        }
        Ok(device)
    }
}
