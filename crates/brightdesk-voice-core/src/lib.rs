#![forbid(unsafe_code)]

//! Provider-neutral, local-only speech recognition contract for Brightdesk-Voice.
//!
//! The tests in this file define language identity, model capability validation,
//! local execution requirements, audio chunk format safety, and transcript
//! preservation before the implementation is added.

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(value: &str) -> LanguageTag {
        LanguageTag::parse(value).expect("test language tag should be valid")
    }

    fn capabilities() -> RecognizerCapabilities {
        RecognizerCapabilities::new(
            "brightdesk.test-model",
            "1.0.0",
            vec![tag("en"), tag("fr"), tag("kmr")],
            vec![RecognitionMode::Streaming, RecognitionMode::Utterance],
            vec![PcmSampleFormat::F32, PcmSampleFormat::I16],
            vec![16_000, 48_000],
            vec![1, 2],
            true,
            true,
            true,
        )
        .expect("test capabilities should be valid")
    }

    fn request(language: LanguageSelection) -> RecognitionRequest {
        RecognitionRequest::new(
            AudioFormat::new(16_000, 1, PcmSampleFormat::F32)
                .expect("audio format should be valid"),
            RecognitionMode::Utterance,
            language,
            Confidence::from_basis_points(8_000).expect("confidence should be valid"),
            false,
        )
    }

    #[test]
    fn parses_bcp47_tags_without_collapsing_specific_languages() {
        let northern_kurdish = tag("kmr");
        let kurdish_macrolanguage = tag("ku");
        let eastern_mari = tag("mhr");
        let mari_macrolanguage = tag("chm");
        let bukusu = tag("bxk");
        let luyia_macrolanguage = tag("luy");

        assert_ne!(northern_kurdish, kurdish_macrolanguage);
        assert_ne!(eastern_mari, mari_macrolanguage);
        assert_ne!(bukusu, luyia_macrolanguage);
        assert_eq!(tag("zh-hant-tw").as_str(), "zh-Hant-TW");
        assert_eq!(tag("en-us").as_str(), "en-US");
        assert_eq!(tag("tl").as_str(), "tl");
        assert_eq!(tag("fil").as_str(), "fil");
    }

    #[test]
    fn rejects_malformed_bcp47_language_tags() {
        for invalid in [
            "",
            " en",
            "en ",
            "-en",
            "en-",
            "en--US",
            "en_US",
            "e",
            "abcdefghi",
            "en-a",
            "en-a-foo-a-bar",
            "en-rozaj-rozaj",
        ] {
            assert!(
                LanguageTag::parse(invalid).is_err(),
                "expected {invalid:?} to be rejected"
            );
        }
    }

    #[test]
    fn confidence_is_bounded_to_zero_through_ten_thousand_basis_points() {
        assert_eq!(Confidence::from_basis_points(0).unwrap().basis_points(), 0);
        assert_eq!(
            Confidence::from_basis_points(10_000)
                .unwrap()
                .basis_points(),
            10_000
        );
        assert!(Confidence::from_basis_points(10_001).is_err());
    }

    #[test]
    fn user_selected_language_is_never_overridden_by_model_detection() {
        let selected = tag("fr");
        let detected = LanguageDetection::new(
            tag("en"),
            Confidence::from_basis_points(9_900).unwrap(),
        );

        let resolution = capabilities().resolve_language(
            &LanguageSelection::Selected(selected.clone()),
            Some(&detected),
            Confidence::from_basis_points(7_500).unwrap(),
        );

        assert_eq!(resolution, LanguageResolution::UserSelected(selected));
    }

    #[test]
    fn automatic_detection_below_threshold_requires_user_selection() {
        let detected = LanguageDetection::new(
            tag("en"),
            Confidence::from_basis_points(6_000).unwrap(),
        );

        let resolution = capabilities().resolve_language(
            &LanguageSelection::Automatic,
            Some(&detected),
            Confidence::from_basis_points(8_000).unwrap(),
        );

        assert_eq!(resolution, LanguageResolution::NeedsUserSelection);
    }

    #[test]
    fn automatic_detection_accepts_only_supported_languages_above_threshold() {
        let detected = LanguageDetection::new(
            tag("kmr"),
            Confidence::from_basis_points(9_100).unwrap(),
        );

        let resolution = capabilities().resolve_language(
            &LanguageSelection::Automatic,
            Some(&detected),
            Confidence::from_basis_points(8_000).unwrap(),
        );

        assert_eq!(resolution, LanguageResolution::Detected(tag("kmr")));
    }

    #[test]
    fn explicit_language_must_be_declared_by_the_selected_model() {
        let request = request(LanguageSelection::Selected(tag("ar")));

        assert_eq!(
            capabilities().validate_request(&request),
            Err(RecognitionError::UnsupportedLanguage)
        );
    }

    #[test]
    fn automatic_selection_requires_model_language_identification() {
        let capabilities = RecognizerCapabilities::new(
            "brightdesk.test-model",
            "1.0.0",
            vec![tag("en")],
            vec![RecognitionMode::Utterance],
            vec![PcmSampleFormat::F32],
            vec![16_000],
            vec![1],
            false,
            false,
            true,
        )
        .unwrap();

        assert_eq!(
            capabilities.validate_request(&request(LanguageSelection::Automatic)),
            Err(RecognitionError::LanguageDetectionUnavailable)
        );
    }

    #[test]
    fn rejects_code_switching_when_the_model_does_not_claim_it() {
        let request = RecognitionRequest::new(
            AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
            RecognitionMode::Utterance,
            LanguageSelection::Selected(tag("en")),
            Confidence::from_basis_points(8_000).unwrap(),
            true,
        );

        let capabilities = RecognizerCapabilities::new(
            "brightdesk.test-model",
            "1.0.0",
            vec![tag("en")],
            vec![RecognitionMode::Utterance],
            vec![PcmSampleFormat::F32],
            vec![16_000],
            vec![1],
            false,
            false,
            true,
        )
        .unwrap();

        assert_eq!(
            capabilities.validate_request(&request),
            Err(RecognitionError::CodeSwitchingUnavailable)
        );
    }

    #[test]
    fn validates_sample_rate_mode_channel_count_and_sample_format() {
        let capabilities = capabilities();

        let unsupported_rate = RecognitionRequest::new(
            AudioFormat::new(44_100, 1, PcmSampleFormat::F32).unwrap(),
            RecognitionMode::Utterance,
            LanguageSelection::Selected(tag("en")),
            Confidence::from_basis_points(8_000).unwrap(),
            false,
        );
        assert_eq!(
            capabilities.validate_request(&unsupported_rate),
            Err(RecognitionError::UnsupportedSampleRate)
        );

        let unsupported_mode = RecognitionRequest::new(
            AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
            RecognitionMode::Batch,
            LanguageSelection::Selected(tag("en")),
            Confidence::from_basis_points(8_000).unwrap(),
            false,
        );
        assert_eq!(
            capabilities.validate_request(&unsupported_mode),
            Err(RecognitionError::UnsupportedMode)
        );

        let unsupported_channels = RecognitionRequest::new(
            AudioFormat::new(16_000, 4, PcmSampleFormat::F32).unwrap(),
            RecognitionMode::Utterance,
            LanguageSelection::Selected(tag("en")),
            Confidence::from_basis_points(8_000).unwrap(),
            false,
        );
        assert_eq!(
            capabilities.validate_request(&unsupported_channels),
            Err(RecognitionError::UnsupportedChannelCount)
        );

        let unsupported_format = RecognitionRequest::new(
            AudioFormat::new(16_000, 1, PcmSampleFormat::I16).unwrap(),
            RecognitionMode::Utterance,
            LanguageSelection::Selected(tag("en")),
            Confidence::from_basis_points(8_000).unwrap(),
            false,
        );
        assert_eq!(
            capabilities.validate_request(&unsupported_format),
            Err(RecognitionError::UnsupportedSampleFormat)
        );
    }

    #[test]
    fn audio_chunks_require_nonempty_channel_aligned_interleaved_samples() {
        let format = AudioFormat::new(16_000, 2, PcmSampleFormat::F32).unwrap();
        assert_eq!(
            AudioChunk::new(format, PcmSamples::F32(&[0.1, 0.2, 0.3, 0.4]))
                .unwrap()
                .frame_count(),
            2
        );
        assert_eq!(
            AudioChunk::new(format, PcmSamples::F32(&[0.1, 0.2, 0.3])),
            Err(RecognitionError::AudioFrameAlignment)
        );
        assert_eq!(
            AudioChunk::new(format, PcmSamples::F32(&[])),
            Err(RecognitionError::EmptyAudioChunk)
        );
    }

    #[test]
    fn audio_chunks_reject_sample_format_mismatches_and_non_finite_float_samples() {
        let float_format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
        assert_eq!(
            AudioChunk::new(float_format, PcmSamples::I16(&[1, 2])),
            Err(RecognitionError::SampleFormatMismatch)
        );
        assert_eq!(
            AudioChunk::new(float_format, PcmSamples::F32(&[0.0, f32::NAN])),
            Err(RecognitionError::NonFiniteSample)
        );
    }

    #[test]
    fn transcript_segments_preserve_exact_unicode_text_and_language_metadata() {
        let text = "مرحبا e\u{301} — १२३";
        let segment = TranscriptSegment::try_new(
            7,
            text,
            Some(tag("ar")),
            SegmentFinality::Partial,
            Some(120),
            Some(450),
        ).unwrap();

        assert_eq!(segment.sequence_number(), 7);
        assert_eq!(segment.text(), text);
        assert_eq!(segment.language(), Some(&tag("ar")));
        assert_eq!(segment.finality(), SegmentFinality::Partial);
        assert_eq!(segment.start_offset_ms(), Some(120));
        assert_eq!(segment.end_offset_ms(), Some(450));
    }

    #[test]
    fn transcript_segment_timing_must_be_ordered() {
        assert_eq!(
            TranscriptSegment::try_new(
                0,
                "hello",
                Some(tag("en")),
                SegmentFinality::Final,
                Some(500),
                Some(400),
            ),
            Err(RecognitionError::InvalidSegmentTiming)
        );
    }

    #[test]
    fn capability_records_reject_empty_ids_duplicate_languages_and_empty_modes() {
        assert_eq!(
            RecognizerCapabilities::new(
                "",
                "1.0.0",
                vec![tag("en")],
                vec![RecognitionMode::Utterance],
                vec![PcmSampleFormat::F32],
                vec![16_000],
                vec![1],
                false,
                false,
                true,
            ),
            Err(RecognitionError::InvalidCapabilities)
        );

        assert_eq!(
            RecognizerCapabilities::new(
                "model",
                "1.0.0",
                vec![tag("en"), tag("EN")],
                vec![RecognitionMode::Utterance],
                vec![PcmSampleFormat::F32],
                vec![16_000],
                vec![1],
                false,
                false,
                true,
            ),
            Err(RecognitionError::InvalidCapabilities)
        );

        assert_eq!(
            RecognizerCapabilities::new(
                "model",
                "1.0.0",
                vec![tag("en")],
                vec![],
                vec![PcmSampleFormat::F32],
                vec![16_000],
                vec![1],
                false,
                false,
                true,
            ),
            Err(RecognitionError::InvalidCapabilities)
        );
    }

    #[test]
    fn selected_language_must_be_capability_checked_before_session_creation() {
        let request = request(LanguageSelection::Selected(tag("ar")));
        assert_eq!(
            capabilities().validate_request(&request),
            Err(RecognitionError::UnsupportedLanguage)
        );
    }
}
