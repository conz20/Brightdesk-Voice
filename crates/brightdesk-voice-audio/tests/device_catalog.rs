use brightdesk_voice_audio::device::{
    AudioDeviceCatalog, AudioDeviceDescriptor, AudioDeviceId, DeviceCatalogError,
    DeviceSelection, DeviceSelectionError,
};

fn device(
    id: &str,
    name: &str,
    supports_input: bool,
    supports_output: bool,
) -> AudioDeviceDescriptor {
    AudioDeviceDescriptor::new(
        AudioDeviceId::new(id).unwrap(),
        name,
        supports_input,
        supports_output,
    )
    .unwrap()
}

#[test]
fn input_and_output_lists_only_include_matching_capabilities() {
    let catalog = AudioDeviceCatalog::new(
        vec![
            device("mic-1", "USB microphone", true, false),
            device("speaker-1", "USB speakers", false, true),
            device("duplex-1", "Headset", true, true),
        ],
        Some(AudioDeviceId::new("mic-1").unwrap()),
        Some(AudioDeviceId::new("speaker-1").unwrap()),
    )
    .unwrap();

    let input_ids: Vec<_> = catalog
        .input_devices()
        .map(|item| item.id().as_str())
        .collect();
    let output_ids: Vec<_> = catalog
        .output_devices()
        .map(|item| item.id().as_str())
        .collect();

    assert_eq!(input_ids, vec!["mic-1", "duplex-1"]);
    assert_eq!(output_ids, vec!["speaker-1", "duplex-1"]);
}

#[test]
fn system_default_selects_the_current_default_input_device() {
    let catalog = AudioDeviceCatalog::new(
        vec![
            device("usb-mic", "USB microphone", true, false),
            device("built-in-mic", "Built-in microphone", true, false),
        ],
        Some(AudioDeviceId::new("built-in-mic").unwrap()),
        None,
    )
    .unwrap();

    let selected = catalog
        .select_input_device(&DeviceSelection::SystemDefault)
        .unwrap();

    assert_eq!(selected.id().as_str(), "built-in-mic");
}

#[test]
fn explicit_device_selection_does_not_silently_fall_back_to_default() {
    let catalog = AudioDeviceCatalog::new(
        vec![
            device("usb-mic", "USB microphone", true, false),
            device("built-in-mic", "Built-in microphone", true, false),
        ],
        Some(AudioDeviceId::new("built-in-mic").unwrap()),
        None,
    )
    .unwrap();

    let result = catalog.select_input_device(&DeviceSelection::Device(
        AudioDeviceId::new("removed-mic").unwrap(),
    ));

    assert_eq!(result, Err(DeviceSelectionError::DeviceNotFound));
}

#[test]
fn output_only_device_cannot_be_selected_for_microphone_capture() {
    let catalog = AudioDeviceCatalog::new(
        vec![
            device("speaker-1", "USB speakers", false, true),
            device("mic-1", "USB microphone", true, false),
        ],
        Some(AudioDeviceId::new("mic-1").unwrap()),
        None,
    )
    .unwrap();

    let result = catalog.select_input_device(&DeviceSelection::Device(
        AudioDeviceId::new("speaker-1").unwrap(),
    ));

    assert_eq!(result, Err(DeviceSelectionError::DeviceDoesNotSupportInput));
}

#[test]
fn duplex_headset_can_be_selected_for_input_and_output() {
    let catalog = AudioDeviceCatalog::new(
        vec![device("headset", "USB headset", true, true)],
        Some(AudioDeviceId::new("headset").unwrap()),
        Some(AudioDeviceId::new("headset").unwrap()),
    )
    .unwrap();

    assert_eq!(
        catalog
            .select_input_device(&DeviceSelection::SystemDefault)
            .unwrap()
            .id()
            .as_str(),
        "headset"
    );
    assert_eq!(
        catalog
            .select_output_device(&DeviceSelection::SystemDefault)
            .unwrap()
            .id()
            .as_str(),
        "headset"
    );
}

#[test]
fn catalog_rejects_duplicate_platform_device_ids() {
    let result = AudioDeviceCatalog::new(
        vec![
            device("duplicate", "First microphone", true, false),
            device("duplicate", "Second microphone", true, false),
        ],
        None,
        None,
    );

    assert_eq!(result, Err(DeviceCatalogError::DuplicateDeviceId));
}

#[test]
fn catalog_rejects_a_default_id_that_is_missing_or_wrong_direction() {
    let missing = AudioDeviceCatalog::new(
        vec![device("mic-1", "USB microphone", true, false)],
        Some(AudioDeviceId::new("missing").unwrap()),
        None,
    );
    assert_eq!(missing, Err(DeviceCatalogError::DefaultDeviceNotFound));

    let wrong_direction = AudioDeviceCatalog::new(
        vec![device("speaker-1", "USB speakers", false, true)],
        Some(AudioDeviceId::new("speaker-1").unwrap()),
        None,
    );
    assert_eq!(
        wrong_direction,
        Err(DeviceCatalogError::DefaultDeviceDoesNotSupportInput)
    );
}

#[test]
fn missing_system_default_is_reported_without_guessing_a_device() {
    let catalog = AudioDeviceCatalog::new(
        vec![device("mic-1", "USB microphone", true, false)],
        None,
        None,
    )
    .unwrap();

    assert_eq!(
        catalog.select_input_device(&DeviceSelection::SystemDefault),
        Err(DeviceSelectionError::DefaultInputUnavailable)
    );
}

#[test]
fn catalog_preserves_the_original_display_name() {
    let catalog = AudioDeviceCatalog::new(
        vec![device("mic-1", "  USB Microphone (Front Panel)  ", true, false)],
        Some(AudioDeviceId::new("mic-1").unwrap()),
        None,
    )
    .unwrap();

    assert_eq!(
        catalog.input_devices().next().unwrap().name(),
        "  USB Microphone (Front Panel)  "
    );
}

#[test]
fn device_id_must_not_be_empty_or_whitespace() {
    assert_eq!(
        AudioDeviceId::new("   "),
        Err(DeviceCatalogError::InvalidDeviceId)
    );
}

#[test]
fn descriptor_requires_a_name_and_at_least_one_direction() {
    assert_eq!(
        AudioDeviceDescriptor::new(
            AudioDeviceId::new("device-1").unwrap(),
            "   ",
            true,
            false,
        ),
        Err(DeviceCatalogError::InvalidDeviceName)
    );

    assert_eq!(
        AudioDeviceDescriptor::new(
            AudioDeviceId::new("device-2").unwrap(),
            "Unknown audio device",
            false,
            false,
        ),
        Err(DeviceCatalogError::NoSupportedDirection)
    );
}


#[test]
fn system_default_selects_the_current_default_output_device() {
    let catalog = AudioDeviceCatalog::new(
        vec![
            device("usb-speakers", "USB speakers", false, true),
            device("built-in-speakers", "Built-in speakers", false, true),
        ],
        None,
        Some(AudioDeviceId::new("built-in-speakers").unwrap()),
    )
    .unwrap();

    assert_eq!(
        catalog
            .select_output_device(&DeviceSelection::SystemDefault)
            .unwrap()
            .id()
            .as_str(),
        "built-in-speakers"
    );
}

#[test]
fn explicit_output_selection_does_not_fall_back_when_the_device_is_missing() {
    let catalog = AudioDeviceCatalog::new(
        vec![device("default-speakers", "Default speakers", false, true)],
        None,
        Some(AudioDeviceId::new("default-speakers").unwrap()),
    )
    .unwrap();

    assert_eq!(
        catalog.select_output_device(&DeviceSelection::Device(
            AudioDeviceId::new("removed-speakers").unwrap(),
        )),
        Err(DeviceSelectionError::DeviceNotFound)
    );
}

#[test]
fn input_only_device_cannot_be_selected_for_playback() {
    let catalog = AudioDeviceCatalog::new(
        vec![
            device("mic-1", "USB microphone", true, false),
            device("speaker-1", "USB speakers", false, true),
        ],
        Some(AudioDeviceId::new("mic-1").unwrap()),
        Some(AudioDeviceId::new("speaker-1").unwrap()),
    )
    .unwrap();

    assert_eq!(
        catalog.select_output_device(&DeviceSelection::Device(
            AudioDeviceId::new("mic-1").unwrap(),
        )),
        Err(DeviceSelectionError::DeviceDoesNotSupportOutput)
    );
}

#[test]
fn catalog_rejects_a_default_output_that_is_missing_or_input_only() {
    let missing = AudioDeviceCatalog::new(
        vec![device("speaker-1", "USB speakers", false, true)],
        None,
        Some(AudioDeviceId::new("missing").unwrap()),
    );
    assert_eq!(missing, Err(DeviceCatalogError::DefaultDeviceNotFound));

    let wrong_direction = AudioDeviceCatalog::new(
        vec![device("mic-1", "USB microphone", true, false)],
        None,
        Some(AudioDeviceId::new("mic-1").unwrap()),
    );
    assert_eq!(
        wrong_direction,
        Err(DeviceCatalogError::DefaultDeviceDoesNotSupportOutput)
    );
}

#[test]
fn audio_device_id_preserves_the_backend_identifier_without_rewriting_it() {
    let original = "  backend:device/opaque-id  ";
    let id = AudioDeviceId::new(original).unwrap();

    assert_eq!(id.as_str(), original);
}

#[test]
fn empty_catalog_has_no_devices_or_implicit_defaults() {
    let catalog = AudioDeviceCatalog::new(Vec::new(), None, None).unwrap();

    assert_eq!(catalog.input_devices().count(), 0);
    assert_eq!(catalog.output_devices().count(), 0);
    assert_eq!(
        catalog.select_input_device(&DeviceSelection::SystemDefault),
        Err(DeviceSelectionError::DefaultInputUnavailable)
    );
    assert_eq!(
        catalog.select_output_device(&DeviceSelection::SystemDefault),
        Err(DeviceSelectionError::DefaultOutputUnavailable)
    );
}
