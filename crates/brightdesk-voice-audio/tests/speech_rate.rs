use brightdesk_voice_core::{LanguageTag, SegmentFinality, TranscriptSegment};

fn transcript_segment(
    sequence_number: u64,
    finality: SegmentFinality,
    start_offset_ms: Option<u64>,
    end_offset_ms: Option<u64>,
) -> TranscriptSegment {
    TranscriptSegment::try_new(
        sequence_number,
        "recognised text is not used as the word count",
        Some(LanguageTag::parse("en-AU").unwrap()),
        finality,
        start_offset_ms,
        end_offset_ms,
    )
    .unwrap()
}

#[test]
fn transcript_segment_timestamps_supply_the_reference_phrase_duration() {
    let segments = vec![
        transcript_segment(0, SegmentFinality::Partial, Some(120), Some(2_100)),
        transcript_segment(1, SegmentFinality::Final, Some(2_100), Some(6_120)),
    ];

    let rate = SpeechRate::from_transcript_segments(14, &segments).unwrap();

    assert_eq!(rate.duration_ms(), 6_000);
    assert_eq!(rate.words_per_minute(), 140.0);
}

#[test]
fn transcript_timing_uses_outer_boundaries_across_overlapping_partial_results() {
    let segments = vec![
        transcript_segment(0, SegmentFinality::Partial, Some(100), Some(4_000)),
        transcript_segment(1, SegmentFinality::Partial, Some(100), Some(4_000)),
        transcript_segment(2, SegmentFinality::Final, Some(100), Some(6_100)),
    ];

    let rate = SpeechRate::from_transcript_segments(14, &segments).unwrap();

    assert_eq!(rate.duration_ms(), 6_000);
    assert_eq!(rate.words_per_minute(), 140.0);
}

#[test]
fn transcript_timing_rejects_empty_or_partially_timed_results() {
    assert_eq!(
        SpeechRate::from_transcript_segments(14, &[]),
        Err(SpeechRateError::EmptySegments)
    );

    let segments = vec![
        transcript_segment(0, SegmentFinality::Partial, Some(100), Some(2_000)),
        transcript_segment(1, SegmentFinality::Final, Some(2_000), None),
    ];
    assert_eq!(
        SpeechRate::from_transcript_segments(14, &segments),
        Err(SpeechRateError::MissingSegmentTiming)
    );
}

use brightdesk_voice_audio::speech_rate::{
    PaceLabel, PaceOutcome, SpeechRate, SpeechRateError,
    GUIDED_ENGLISH_TEST_WORD_COUNT,
};

#[test]
fn guided_english_phrase_has_a_fourteen_word_reference_count() {
    let rate = SpeechRate::from_utterance_timing(
        GUIDED_ENGLISH_TEST_WORD_COUNT,
        1_000,
        7_000,
    )
    .unwrap();

    assert_eq!(rate.reference_word_count(), 14);
    assert_eq!(rate.duration_ms(), 6_000);
    assert_eq!(rate.words_per_minute(), 140.0);
}

#[test]
fn normal_attempt_provides_the_single_speaker_baseline() {
    let rate = SpeechRate::from_utterance_timing(14, 1_000, 7_000).unwrap();

    let assessment = rate.normal_baseline();

    assert_eq!(assessment.requested_label(), PaceLabel::Normal);
    assert_eq!(assessment.outcome(), PaceOutcome::Baseline);
    assert_eq!(assessment.measured_words_per_minute(), 140.0);
    assert_eq!(assessment.baseline_words_per_minute(), Some(140.0));
    assert_eq!(assessment.deviation_percent(), Some(0.0));
}

#[test]
fn slow_attempt_must_be_at_least_fifteen_percent_slower_than_own_baseline() {
    let baseline = SpeechRate::from_utterance_timing(14, 1_000, 7_000).unwrap();
    let slow = SpeechRate::from_utterance_timing(14, 1_000, 8_200).unwrap();

    let assessment = slow.compare_to_baseline(PaceLabel::Slow, &baseline).unwrap();

    assert_eq!(assessment.outcome(), PaceOutcome::TargetMet);
    assert!(assessment.deviation_percent().unwrap() <= -15.0);
}

#[test]
fn fast_attempt_must_be_at_least_fifteen_percent_faster_than_own_baseline() {
    let baseline = SpeechRate::from_utterance_timing(14, 1_000, 7_000).unwrap();
    let fast = SpeechRate::from_utterance_timing(14, 1_000, 6_000).unwrap();

    let assessment = fast.compare_to_baseline(PaceLabel::Fast, &baseline).unwrap();

    assert_eq!(assessment.outcome(), PaceOutcome::TargetMet);
    assert!(assessment.deviation_percent().unwrap() >= 15.0);
}

#[test]
fn fifteen_percent_comparison_boundary_is_deterministic() {
    let baseline = SpeechRate::from_utterance_timing(14, 1_000, 7_000).unwrap();

    let just_under_slow_threshold =
        SpeechRate::from_utterance_timing(14, 1_000, 8_058).unwrap();
    let at_or_over_slow_threshold =
        SpeechRate::from_utterance_timing(14, 1_000, 8_059).unwrap();
    let just_under_fast_threshold =
        SpeechRate::from_utterance_timing(14, 1_000, 6_218).unwrap();
    let at_or_over_fast_threshold =
        SpeechRate::from_utterance_timing(14, 1_000, 6_217).unwrap();

    assert_eq!(
        just_under_slow_threshold
            .compare_to_baseline(PaceLabel::Slow, &baseline)
            .unwrap()
            .outcome(),
        PaceOutcome::Inconclusive
    );
    assert_eq!(
        at_or_over_slow_threshold
            .compare_to_baseline(PaceLabel::Slow, &baseline)
            .unwrap()
            .outcome(),
        PaceOutcome::TargetMet
    );
    assert_eq!(
        just_under_fast_threshold
            .compare_to_baseline(PaceLabel::Fast, &baseline)
            .unwrap()
            .outcome(),
        PaceOutcome::Inconclusive
    );
    assert_eq!(
        at_or_over_fast_threshold
            .compare_to_baseline(PaceLabel::Fast, &baseline)
            .unwrap()
            .outcome(),
        PaceOutcome::TargetMet
    );
}

#[test]
fn modest_speed_change_is_reported_as_inconclusive_not_as_a_success() {
    let baseline = SpeechRate::from_utterance_timing(14, 1_000, 7_000).unwrap();
    let slightly_slow = SpeechRate::from_utterance_timing(14, 1_000, 7_500).unwrap();

    let assessment = slightly_slow
        .compare_to_baseline(PaceLabel::Slow, &baseline)
        .unwrap();

    assert_eq!(assessment.outcome(), PaceOutcome::Inconclusive);
}

#[test]
fn wrong_direction_is_reported_as_inconclusive() {
    let baseline = SpeechRate::from_utterance_timing(14, 1_000, 7_000).unwrap();
    let faster_than_baseline = SpeechRate::from_utterance_timing(14, 1_000, 6_000).unwrap();

    let assessment = faster_than_baseline
        .compare_to_baseline(PaceLabel::Slow, &baseline)
        .unwrap();

    assert_eq!(assessment.outcome(), PaceOutcome::Inconclusive);
    assert!(assessment.deviation_percent().unwrap() > 0.0);
}

#[test]
fn comparisons_require_the_same_reference_phrase_and_a_non_normal_label() {
    let baseline = SpeechRate::from_utterance_timing(14, 1_000, 7_000).unwrap();
    let different_phrase = SpeechRate::from_utterance_timing(13, 1_000, 7_000).unwrap();

    assert_eq!(
        different_phrase.compare_to_baseline(PaceLabel::Slow, &baseline),
        Err(SpeechRateError::ReferenceWordCountMismatch)
    );
    assert_eq!(
        baseline.compare_to_baseline(PaceLabel::Normal, &baseline),
        Err(SpeechRateError::NormalIsBaseline)
    );
}

#[test]
fn speech_rate_rejects_empty_reference_and_invalid_time_boundaries() {
    assert_eq!(
        SpeechRate::from_utterance_timing(0, 1_000, 7_000),
        Err(SpeechRateError::EmptyReference)
    );
    assert_eq!(
        SpeechRate::from_utterance_timing(14, 7_000, 7_000),
        Err(SpeechRateError::InvalidTiming)
    );
    assert_eq!(
        SpeechRate::from_utterance_timing(14, 8_000, 7_000),
        Err(SpeechRateError::InvalidTiming)
    );
}


#[test]
fn every_speech_rate_error_has_a_clear_display_message() {
    assert_eq!(
        SpeechRateError::EmptyReference.to_string(),
        "speaking-rate reference must contain at least one word"
    );
    assert_eq!(
        SpeechRateError::InvalidTiming.to_string(),
        "utterance end time must be later than its start time"
    );
    assert_eq!(
        SpeechRateError::ReferenceWordCountMismatch.to_string(),
        "speaking-rate comparisons must use the same reference phrase"
    );
    assert_eq!(
        SpeechRateError::NormalIsBaseline.to_string(),
        "normal pace is the baseline; compare only slow or fast attempts"
    );
    assert_eq!(
        SpeechRateError::EmptySegments.to_string(),
        "speaking-rate measurement requires at least one transcript segment"
    );
    assert_eq!(
        SpeechRateError::MissingSegmentTiming.to_string(),
        "every transcript segment must include start and end timestamps"
    );
}
