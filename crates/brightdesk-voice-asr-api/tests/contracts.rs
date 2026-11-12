use std::time::Duration;

use brightdesk_voice_asr_api::{
    AudioChunk, AudioFormat, LanguageSelection, RecognitionConfig, RecognitionErrorKind,
    RecognitionEvent, RecognitionMode, RecognizerCapabilities, SpeechRecognizer,
    TranscriptSegment, MAX_AUDIO_CHUNK_BYTES,
};

fn streaming_capabilities() -> RecognizerCapabilities {
    RecognizerCapabilities::new(
        vec![RecognitionMode::Streaming, RecognitionMode::Utterance],
        vec![16_000, 48_000],
        vec![1, 2],
        true,
        true,
        true,
    )
    .with_supported_language_tags(vec!["en-AU".to_owned(), "zh-Hant-TW".to_owned()])
    .unwrap()
}

#[test]
fn accepts_supported_sample_rates_and_channel_counts() {
    assert!(AudioFormat::new(16_000, 1).is_ok());
    assert!(AudioFormat::new(48_000, 2).is_ok());
}

#[test]
fn rejects_zero_or_out_of_range_audio_formats() {
    assert_eq!(
        AudioFormat::new(0, 1).unwrap_err().kind(),
        RecognitionErrorKind::InvalidAudioFormat
    );
    assert_eq!(
        AudioFormat::new(16_000, 0).unwrap_err().kind(),
        RecognitionErrorKind::InvalidAudioFormat
    );
    assert_eq!(
        AudioFormat::new(7_999, 1).unwrap_err().kind(),
        RecognitionErrorKind::InvalidAudioFormat
    );
    assert_eq!(
        AudioFormat::new(192_001, 1).unwrap_err().kind(),
        RecognitionErrorKind::InvalidAudioFormat
    );
    assert_eq!(
        AudioFormat::new(16_000, 9).unwrap_err().kind(),
        RecognitionErrorKind::InvalidAudioFormat
    );
}

#[test]
fn audio_chunk_exposes_borrowed_samples_and_frame_count() {
    let format = AudioFormat::new(16_000, 2).unwrap();
    let samples = [0.0_f32, 0.1, -0.1, 0.2, -0.2, 0.0];
    let chunk = AudioChunk::new(&samples, format, 7, Duration::from_millis(30)).unwrap();

    assert_eq!(chunk.samples(), &samples);
    assert_eq!(chunk.sequence_number(), 7);
    assert_eq!(chunk.timestamp(), Duration::from_millis(30));
    assert_eq!(chunk.frame_count(), 3);
    assert_eq!(chunk.format(), format);
}

#[test]
fn rejects_empty_audio_chunks() {
    let format = AudioFormat::new(16_000, 1).unwrap();
    let error = AudioChunk::new(&[], format, 0, Duration::ZERO).unwrap_err();

    assert_eq!(error.kind(), RecognitionErrorKind::InvalidAudioChunk);
}

#[test]
fn rejects_audio_chunks_that_split_a_multichannel_frame() {
    let format = AudioFormat::new(16_000, 2).unwrap();
    let error = AudioChunk::new(&[0.1, 0.2, 0.3], format, 0, Duration::ZERO).unwrap_err();

    assert_eq!(error.kind(), RecognitionErrorKind::InvalidAudioChunk);
}

#[test]
fn rejects_non_finite_audio_samples() {
    let format = AudioFormat::new(16_000, 1).unwrap();
    for sample in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let error = AudioChunk::new(&[sample], format, 0, Duration::ZERO).unwrap_err();
        assert_eq!(error.kind(), RecognitionErrorKind::InvalidAudioChunk);
    }
}

#[test]
fn bounds_each_audio_chunk_before_it_reaches_a_provider() {
    let format = AudioFormat::new(16_000, 1).unwrap();
    let samples = vec![0.0_f32; MAX_AUDIO_CHUNK_BYTES / std::mem::size_of::<f32>() + 1];
    let error = AudioChunk::new(&samples, format, 0, Duration::ZERO).unwrap_err();

    assert_eq!(error.kind(), RecognitionErrorKind::AudioChunkTooLarge);
}

#[test]
fn validates_streaming_configuration_against_provider_capabilities() {
    let capabilities = streaming_capabilities();
    let format = AudioFormat::new(16_000, 1).unwrap();
    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::Automatic,
    )
    .with_partial_results(true)
    .with_punctuation(true);

    assert!(capabilities.validate(&config, format).is_ok());
}

#[test]
fn rejects_audio_formats_not_supported_by_the_selected_provider() {
    let capabilities = streaming_capabilities();
    let format = AudioFormat::new(44_100, 1).unwrap();
    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::Automatic,
    );

    assert_eq!(
        capabilities.validate(&config, format).unwrap_err().kind(),
        RecognitionErrorKind::UnsupportedAudioFormat
    );
}

#[test]
fn rejects_automatic_language_detection_when_provider_cannot_identify_language() {
    let capabilities = RecognizerCapabilities::new(
        vec![RecognitionMode::Streaming],
        vec![16_000],
        vec![1],
        false,
        true,
        true,
    );
    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::Automatic,
    );
    let format = AudioFormat::new(16_000, 1).unwrap();

    assert_eq!(
        capabilities.validate(&config, format).unwrap_err().kind(),
        RecognitionErrorKind::UnsupportedLanguageIdentification
    );
}

#[test]
fn rejects_partial_results_for_utterance_mode() {
    let capabilities = streaming_capabilities();
    let config = RecognitionConfig::new(
        RecognitionMode::Utterance,
        LanguageSelection::fixed("en-AU").unwrap(),
    )
    .with_partial_results(true);
    let format = AudioFormat::new(16_000, 1).unwrap();

    assert_eq!(
        capabilities.validate(&config, format).unwrap_err().kind(),
        RecognitionErrorKind::UnsupportedFeature
    );
}

#[test]
fn validates_language_tags_without_rewriting_the_callers_value() {
    let tag = LanguageSelection::fixed("zh-Hant-TW").unwrap();
    assert_eq!(tag.language_tag(), Some("zh-Hant-TW"));

    assert!(LanguageSelection::fixed("en--AU").is_err());
    assert!(LanguageSelection::fixed(" en-AU").is_err());
    assert!(LanguageSelection::fixed("").is_err());
}

#[test]
fn transcript_segments_preserve_unicode_and_timestamp_boundaries() {
    let start = Duration::from_millis(120);
    let end = Duration::from_millis(950);
    let segment = TranscriptSegment::new(
        4,
        "こんにちは — مرحبًا — hello".to_owned(),
        start,
        end,
        Some("ja-JP".to_owned()),
    )
    .unwrap();

    assert_eq!(segment.sequence_number(), 4);
    assert_eq!(segment.text(), "こんにちは — مرحبًا — hello");
    assert_eq!(segment.start(), start);
    assert_eq!(segment.end(), end);
    assert_eq!(segment.language_tag(), Some("ja-JP"));
}

#[test]
fn rejects_transcript_segments_with_empty_text_or_reversed_timestamps() {
    assert_eq!(
        TranscriptSegment::new(
            0,
            "  ".to_owned(),
            Duration::ZERO,
            Duration::from_millis(1),
            None,
        )
        .unwrap_err()
        .kind(),
        RecognitionErrorKind::InvalidTranscript
    );
    assert_eq!(
        TranscriptSegment::new(
            0,
            "spoken words".to_owned(),
            Duration::from_millis(2),
            Duration::from_millis(1),
            None,
        )
        .unwrap_err()
        .kind(),
        RecognitionErrorKind::InvalidTranscript
    );
}

#[test]
fn recognition_events_keep_partial_and_final_output_distinct() {
    let partial = RecognitionEvent::Partial {
        revision: 2,
        text: "hello".to_owned(),
        language_tag: Some("en-AU".to_owned()),
    };
    let final_segment = TranscriptSegment::new(
        1,
        "hello".to_owned(),
        Duration::ZERO,
        Duration::from_millis(400),
        Some("en-AU".to_owned()),
    )
    .unwrap();
    let final_event = RecognitionEvent::Final(final_segment);

    assert!(matches!(partial, RecognitionEvent::Partial { revision: 2, .. }));
    assert!(matches!(final_event, RecognitionEvent::Final(_)));
}

#[test]
fn recognizer_trait_objects_are_send_for_worker_thread_ownership() {
    fn assert_send<T: Send>() {}
    assert_send::<Box<dyn SpeechRecognizer>>();
}

#[test]
fn rejects_recognition_modes_not_advertised_by_the_provider() {
    let capabilities = RecognizerCapabilities::new(
        vec![RecognitionMode::Utterance],
        vec![16_000],
        vec![1],
        true,
        false,
        false,
    );
    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::fixed("en-AU").unwrap(),
    );
    let format = AudioFormat::new(16_000, 1).unwrap();

    assert_eq!(
        capabilities.validate(&config, format).unwrap_err().kind(),
        RecognitionErrorKind::UnsupportedMode
    );
}

#[test]
fn rejects_punctuation_when_provider_does_not_advertise_it() {
    let capabilities = RecognizerCapabilities::new(
        vec![RecognitionMode::Utterance],
        vec![16_000],
        vec![1],
        false,
        false,
        false,
    )
    .with_supported_language_tags(vec!["en-AU".to_owned()])
    .unwrap();
    let config = RecognitionConfig::new(
        RecognitionMode::Utterance,
        LanguageSelection::fixed("en-AU").unwrap(),
    )
    .with_punctuation(true);
    let format = AudioFormat::new(16_000, 1).unwrap();

    assert_eq!(
        capabilities.validate(&config, format).unwrap_err().kind(),
        RecognitionErrorKind::UnsupportedFeature
    );
}

#[test]
fn rejects_invalid_language_metadata_in_final_transcript() {
    assert_eq!(
        TranscriptSegment::new(
            1,
            "spoken words".to_owned(),
            Duration::ZERO,
            Duration::from_millis(500),
            Some("en--AU".to_owned()),
        )
        .unwrap_err()
        .kind(),
        RecognitionErrorKind::InvalidTranscript
    );
}

#[test]
fn audio_chunks_borrow_the_callers_sample_storage_without_copying() {
    let format = AudioFormat::new(16_000, 1).unwrap();
    let samples = [0.1_f32, -0.2, 0.3];
    let chunk = AudioChunk::new(&samples, format, 0, Duration::ZERO).unwrap();

    assert!(std::ptr::eq(chunk.samples().as_ptr(), samples.as_ptr()));
}

#[test]
fn rejects_languages_not_advertised_by_the_selected_provider() {
    let capabilities = streaming_capabilities();
    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::fixed("fr-FR").unwrap(),
    );
    let format = AudioFormat::new(16_000, 1).unwrap();

    assert_eq!(
        capabilities.validate(&config, format).unwrap_err().kind(),
        RecognitionErrorKind::UnsupportedLanguage
    );
}

#[test]
fn provider_language_capabilities_are_case_insensitive_and_explicit() {
    let capabilities = streaming_capabilities();
    assert_eq!(
        capabilities.supported_language_tags(),
        &["en-AU".to_owned(), "zh-Hant-TW".to_owned()]
    );

    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::fixed("EN-au").unwrap(),
    );
    assert!(capabilities
        .validate(&config, AudioFormat::new(16_000, 1).unwrap())
        .is_ok());
}

#[test]
fn rejects_duplicate_provider_language_tags_even_when_case_differs() {
    let result = RecognizerCapabilities::new(
        vec![RecognitionMode::Streaming],
        vec![16_000],
        vec![1],
        true,
        true,
        false,
    )
    .with_supported_language_tags(vec!["en-AU".to_owned(), "EN-au".to_owned()]);

    assert_eq!(
        result.unwrap_err().kind(),
        RecognitionErrorKind::InvalidConfiguration
    );
}

#[test]
fn rejects_invalid_provider_language_tags() {
    let result = RecognizerCapabilities::new(
        vec![RecognitionMode::Streaming],
        vec![16_000],
        vec![1],
        true,
        true,
        false,
    )
    .with_supported_language_tags(vec!["en--AU".to_owned()]);

    assert_eq!(
        result.unwrap_err().kind(),
        RecognitionErrorKind::InvalidLanguageTag
    );
}

#[test]
fn rejects_fixed_language_when_provider_advertises_no_languages() {
    let capabilities = RecognizerCapabilities::new(
        vec![RecognitionMode::Utterance],
        vec![16_000],
        vec![1],
        false,
        false,
        false,
    );
    let config = RecognitionConfig::new(
        RecognitionMode::Utterance,
        LanguageSelection::fixed("en-AU").unwrap(),
    );

    assert_eq!(
        capabilities
            .validate(&config, AudioFormat::new(16_000, 1).unwrap())
            .unwrap_err()
            .kind(),
        RecognitionErrorKind::UnsupportedLanguage
    );
}

#[test]
fn rejects_automatic_detection_when_provider_has_no_declared_language_coverage() {
    let capabilities = RecognizerCapabilities::new(
        vec![RecognitionMode::Streaming],
        vec![16_000],
        vec![1],
        true,
        true,
        false,
    );
    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::Automatic,
    );

    assert_eq!(
        capabilities
            .validate(&config, AudioFormat::new(16_000, 1).unwrap())
            .unwrap_err()
            .kind(),
        RecognitionErrorKind::UnsupportedLanguageIdentification
    );
}

#[test]
fn validates_fixed_language_tags_even_if_enum_variant_bypasses_constructor() {
    let capabilities = streaming_capabilities();
    let config = RecognitionConfig::new(
        RecognitionMode::Streaming,
        LanguageSelection::Fixed("en--AU".to_owned()),
    );

    assert_eq!(
        capabilities
            .validate(&config, AudioFormat::new(16_000, 1).unwrap())
            .unwrap_err()
            .kind(),
        RecognitionErrorKind::InvalidLanguageTag
    );
}

#[test]
fn exposes_exact_provider_language_support_for_detected_language_results() {
    let capabilities = streaming_capabilities();

    assert!(capabilities.supports_language_tag("en-au"));
    assert!(capabilities.supports_language_tag("zh-hant-tw"));
    assert!(!capabilities.supports_language_tag("fr-FR"));
    assert!(!capabilities.supports_language_tag("bad--tag"));
}

#[test]
fn validates_detected_languages_on_partial_events() {
    let capabilities = streaming_capabilities();
    let supported = RecognitionEvent::Partial {
        revision: 1,
        text: "hello".to_owned(),
        language_tag: Some("en-au".to_owned()),
    };
    let unsupported = RecognitionEvent::Partial {
        revision: 2,
        text: "bonjour".to_owned(),
        language_tag: Some("fr-FR".to_owned()),
    };

    assert!(capabilities.validate_event(&supported).is_ok());
    assert_eq!(
        capabilities.validate_event(&unsupported).unwrap_err().kind(),
        RecognitionErrorKind::UnsupportedLanguage
    );
}

#[test]
fn validates_detected_languages_on_final_events() {
    let capabilities = streaming_capabilities();
    let supported = TranscriptSegment::new(
        1,
        "你好".to_owned(),
        Duration::ZERO,
        Duration::from_millis(300),
        Some("zh-Hant-TW".to_owned()),
    )
    .unwrap();
    let unsupported = TranscriptSegment::new(
        2,
        "bonjour".to_owned(),
        Duration::ZERO,
        Duration::from_millis(300),
        Some("fr-FR".to_owned()),
    )
    .unwrap();

    assert!(capabilities
        .validate_event(&RecognitionEvent::Final(supported))
        .is_ok());
    assert_eq!(
        capabilities
            .validate_event(&RecognitionEvent::Final(unsupported))
            .unwrap_err()
            .kind(),
        RecognitionErrorKind::UnsupportedLanguage
    );
}

#[test]
fn permits_unspecified_result_language_when_provider_has_no_reliable_detection() {
    let capabilities = streaming_capabilities();
    let event = RecognitionEvent::Partial {
        revision: 1,
        text: "some spoken words".to_owned(),
        language_tag: None,
    };

    assert!(capabilities.validate_event(&event).is_ok());
}
