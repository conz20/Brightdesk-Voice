#[cfg(test)]
mod tests {
    use super::{
        classify_capability_error, map_cpal_error, map_discovery_error,
        usable_sample_format,
    };
    use crate::capture::{CaptureStreamError, InputSampleFormat};
    use crate::device::DeviceDiscoveryError;
    use cpal::{ErrorKind, SampleFormat};

    #[test]
    fn maps_every_cpal_stream_error_to_a_content_free_brightdesk_error() {
        let cases = [
            (ErrorKind::DeviceBusy, CaptureStreamError::DeviceBusy),
            (ErrorKind::DeviceChanged, CaptureStreamError::DeviceChanged),
            (ErrorKind::DeviceNotAvailable, CaptureStreamError::DeviceNotAvailable),
            (ErrorKind::HostUnavailable, CaptureStreamError::HostUnavailable),
            (ErrorKind::InvalidInput, CaptureStreamError::InvalidInput),
            (ErrorKind::PermissionDenied, CaptureStreamError::PermissionDenied),
            (ErrorKind::RealtimeDenied, CaptureStreamError::RealtimeDenied),
            (ErrorKind::ResourceExhausted, CaptureStreamError::ResourceExhausted),
            (ErrorKind::StreamInvalidated, CaptureStreamError::StreamInvalidated),
            (ErrorKind::UnsupportedConfig, CaptureStreamError::UnsupportedConfiguration),
            (ErrorKind::UnsupportedOperation, CaptureStreamError::UnsupportedOperation),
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
    fn maps_device_discovery_failures_without_discarding_permission_and_host_errors() {
        assert_eq!(
            map_discovery_error(ErrorKind::HostUnavailable),
            DeviceDiscoveryError::HostUnavailable
        );
        assert_eq!(
            map_discovery_error(ErrorKind::DeviceNotAvailable),
            DeviceDiscoveryError::DeviceNotAvailable
        );
        assert_eq!(
            map_discovery_error(ErrorKind::PermissionDenied),
            DeviceDiscoveryError::PermissionDenied
        );
        assert_eq!(
            map_discovery_error(ErrorKind::DeviceBusy),
            DeviceDiscoveryError::DeviceBusy
        );
        assert_eq!(
            map_discovery_error(ErrorKind::UnsupportedConfig),
            DeviceDiscoveryError::UnsupportedConfiguration
        );
        assert_eq!(
            map_discovery_error(ErrorKind::BackendError),
            DeviceDiscoveryError::BackendFailure
        );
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
}
