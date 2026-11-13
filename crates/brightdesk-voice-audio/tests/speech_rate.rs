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
