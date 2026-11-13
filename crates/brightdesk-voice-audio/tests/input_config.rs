use brightdesk_voice_audio::{
    capture::{CaptureConfig, InputSampleFormat},
    device::{select_input_capture_config, InputConfigRange, InputConfigSelectionError},
};

fn range(
    minimum: u32,
    maximum: u32,
    channels: u16,
    format: InputSampleFormat,
) -> InputConfigRange {
    InputConfigRange::new(minimum, maximum, channels, format).unwrap()
}

#[test]
fn prefers_48_khz_over_44_1_khz_even_when_ranges_are_returned_in_reverse_order() {
    let ranges = [
        range(44_100, 44_100, 1, InputSampleFormat::F32),
        range(48_000, 48_000, 2, InputSampleFormat::I16),
    ];

    assert_eq!(
        select_input_capture_config(&ranges).unwrap(),
        CaptureConfig {
            sample_rate_hz: 48_000,
            channel_count: 2,
            sample_format: InputSampleFormat::I16,
        }
    );
}

#[test]
fn prefers_f32_over_i16_when_both_support_the_same_preferred_rate() {
    let ranges = [
        range(48_000, 48_000, 1, InputSampleFormat::I16),
        range(48_000, 96_000, 1, InputSampleFormat::F32),
    ];

    assert_eq!(
        select_input_capture_config(&ranges).unwrap().sample_format,
        InputSampleFormat::F32
    );
}

#[test]
fn uses_i16_when_no_f32_range_is_available() {
    let ranges = [range(48_000, 48_000, 1, InputSampleFormat::I16)];

    assert_eq!(
        select_input_capture_config(&ranges).unwrap(),
        CaptureConfig {
            sample_rate_hz: 48_000,
            channel_count: 1,
            sample_format: InputSampleFormat::I16,
        }
    );
}

#[test]
fn uses_44_1_khz_when_48_khz_is_not_supported() {
    let ranges = [
        range(44_100, 44_100, 1, InputSampleFormat::F32),
        range(32_000, 44_000, 1, InputSampleFormat::F32),
    ];

    assert_eq!(
        select_input_capture_config(&ranges).unwrap().sample_rate_hz,
        44_100
    );
}

#[test]
fn uses_the_lowest_advertised_rate_when_standard_rates_are_unavailable() {
    let ranges = [
        range(96_000, 192_000, 2, InputSampleFormat::F32),
        range(32_000, 48_000, 1, InputSampleFormat::I16),
    ];

    assert_eq!(
        select_input_capture_config(&ranges).unwrap(),
        CaptureConfig {
            sample_rate_hz: 32_000,
            channel_count: 1,
            sample_format: InputSampleFormat::I16,
        }
    );
}

#[test]
fn uses_fewer_channels_when_fallback_rates_and_formats_are_equal() {
    let ranges = [
        range(32_000, 48_000, 2, InputSampleFormat::F32),
        range(32_000, 48_000, 1, InputSampleFormat::F32),
    ];

    assert_eq!(
        select_input_capture_config(&ranges).unwrap().channel_count,
        1
    );
}

#[test]
fn rejects_an_empty_supported_input_configuration_list() {
    assert_eq!(
        select_input_capture_config(&[]),
        Err(InputConfigSelectionError::NoSupportedConfiguration)
    );
}

#[test]
fn rejects_invalid_supported_input_ranges() {
    assert_eq!(
        InputConfigRange::new(48_000, 44_100, 1, InputSampleFormat::F32),
        Err(InputConfigSelectionError::InvalidRange)
    );
    assert_eq!(
        InputConfigRange::new(0, 48_000, 1, InputSampleFormat::F32),
        Err(InputConfigSelectionError::InvalidRange)
    );
    assert_eq!(
        InputConfigRange::new(16_000, 48_000, 0, InputSampleFormat::I16),
        Err(InputConfigSelectionError::InvalidRange)
    );
}
