//! Provider-neutral audio-device discovery and selection types.
//!
//! A platform backend populates this catalog from the operating system. Device
//! IDs are opaque backend identifiers; callers must re-enumerate after device
//! removal or host changes rather than assuming an ID remains available.

use std::collections::HashSet;
use std::error::Error;
use std::fmt;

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
