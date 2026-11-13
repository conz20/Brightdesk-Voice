use brightdesk_voice_audio::device::{
    AudioDeviceCatalog, AudioDeviceId, AudioDeviceProbe, DeviceCatalogError,
    DeviceDiscoveryError,
};

fn probe(
    id: &str,
    name: &str,
    input: Result<bool, DeviceDiscoveryError>,
    output: Result<bool, DeviceDiscoveryError>,
) -> AudioDeviceProbe {
    AudioDeviceProbe::new(
        AudioDeviceId::new(id).unwrap(),
        name,
        input,
        output,
    )
}

#[test]
fn discovery_builds_one_catalogue_entry_for_duplex_devices() {
    let catalog = AudioDeviceCatalog::from_probes(
        vec![
            probe("headset", "USB headset", Ok(true), Ok(true)),
            probe("speakers", "USB speakers", Ok(false), Ok(true)),
            probe("mic", "USB microphone", Ok(true), Ok(false)),
        ],
        Some(AudioDeviceId::new("headset").unwrap()),
        Some(AudioDeviceId::new("headset").unwrap()),
    )
    .unwrap();

    assert_eq!(catalog.input_devices().count(), 2);
    assert_eq!(catalog.output_devices().count(), 2);
    assert_eq!(
        catalog.default_input_device().unwrap().id().as_str(),
        "headset"
    );
    assert_eq!(
        catalog.default_output_device().unwrap().id().as_str(),
        "headset"
    );
}

#[test]
fn unsupported_capability_is_distinct_from_a_failed_input_probe() {
    let result = AudioDeviceCatalog::from_probes(
        vec![
            probe(
                "mic",
                "USB microphone",
                Err(DeviceDiscoveryError::PermissionDenied),
                Ok(false),
            ),
            probe("speakers", "USB speakers", Ok(false), Ok(true)),
        ],
        None,
        None,
    );

    assert_eq!(result, Err(DeviceDiscoveryError::PermissionDenied));
}

#[test]
fn failed_output_probe_is_not_misreported_as_no_output() {
    let result = AudioDeviceCatalog::from_probes(
        vec![probe(
            "headset",
            "USB headset",
            Ok(true),
            Err(DeviceDiscoveryError::DeviceNotAvailable),
        )],
        None,
        None,
    );

    assert_eq!(result, Err(DeviceDiscoveryError::DeviceNotAvailable));
}

#[test]
fn a_device_removed_during_enumeration_invalidates_the_whole_snapshot() {
    let result = AudioDeviceCatalog::from_probes(
        vec![
            probe("mic", "USB microphone", Ok(true), Ok(false)),
            probe(
                "headset",
                "USB headset",
                Err(DeviceDiscoveryError::DeviceNotAvailable),
                Ok(true),
            ),
        ],
        Some(AudioDeviceId::new("mic").unwrap()),
        None,
    );

    assert_eq!(result, Err(DeviceDiscoveryError::DeviceNotAvailable));
}

#[test]
fn probes_without_either_direction_are_excluded_without_guessing() {
    let catalog = AudioDeviceCatalog::from_probes(
        vec![
            probe("unknown", "Unavailable device", Ok(false), Ok(false)),
            probe("mic", "USB microphone", Ok(true), Ok(false)),
        ],
        Some(AudioDeviceId::new("mic").unwrap()),
        None,
    )
    .unwrap();

    assert_eq!(catalog.input_devices().count(), 1);
    assert_eq!(catalog.output_devices().count(), 0);
}

#[test]
fn default_ids_are_validated_against_the_completed_probe_snapshot() {
    let result = AudioDeviceCatalog::from_probes(
        vec![probe("mic", "USB microphone", Ok(true), Ok(false))],
        Some(AudioDeviceId::new("removed-mic").unwrap()),
        None,
    );

    assert_eq!(
        result,
        Err(DeviceDiscoveryError::InvalidCatalog(
            DeviceCatalogError::DefaultDeviceNotFound
        ))
    );
}
