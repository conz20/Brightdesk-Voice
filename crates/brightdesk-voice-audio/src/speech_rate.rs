//! Speaking-rate measurements for the guided, single-speaker acceptance test.
//!
//! Rates are derived from the known reference phrase word count and the
//! utterance's speech start/end offsets. They are not derived from the
//! recognizer's returned word count, so recognition omissions or insertions
//! cannot distort the speaking-rate measurement.

use std::error::Error;
use std::fmt;

use brightdesk_voice_core::TranscriptSegment;

/// Word count of the fixed English pace-comparison phrase in the acceptance guide.
pub const GUIDED_ENGLISH_TEST_WORD_COUNT: u32 = 14;

/// Minimum difference from the speaker's own baseline required for a pace attempt.
pub const MIN_PACE_DIFFERENCE_PERCENT: u8 = 15;

/// The pace instruction given to the speaker for one attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaceLabel {
    /// The speaker's usual, comfortable conversational pace.
    Normal,
    /// A little slower than the speaker's own normal pace.
    Slow,
    /// A little faster than the speaker's own normal pace.
    Fast,
}

/// Whether the requested pace was distinct enough to compare with the baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaceOutcome {
    /// This is the normal attempt used as the speaker-specific baseline.
    Baseline,
    /// The measured rate moved in the requested direction by at least 15%.
    TargetMet,
    /// The measured rate did not differ enough, or moved in the opposite direction.
    Inconclusive,
}

/// Invalid input when measuring or comparing a speaking rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechRateError {
    /// The reference utterance must contain at least one word.
    EmptyReference,
    /// The end offset must be later than the start offset.
    InvalidTiming,
    /// Both attempts must use the same fixed reference phrase word count.
    ReferenceWordCountMismatch,
    /// The normal attempt is the baseline and cannot be compared to itself as a variant.
    NormalIsBaseline,
    /// No transcript segments were supplied for this utterance.
    EmptySegments,
    /// At least one segment is missing a start or end timestamp.
    MissingSegmentTiming,
}

impl fmt::Display for SpeechRateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyReference => "speaking-rate reference must contain at least one word",
            Self::InvalidTiming => "utterance end time must be later than its start time",
            Self::ReferenceWordCountMismatch => {
                "speaking-rate comparisons must use the same reference phrase"
            }
            Self::NormalIsBaseline => {
                "normal pace is the baseline; compare only slow or fast attempts"
            }
            Self::EmptySegments => {
                "speaking-rate measurement requires at least one transcript segment"
            }
            Self::MissingSegmentTiming => {
                "every transcript segment must include start and end timestamps"
            }
        })
    }
}

impl Error for SpeechRateError {}

/// Speaking rate measured from one utterance's speech boundaries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeechRate {
    reference_word_count: u32,
    duration_ms: u64,
    words_per_minute: f64,
}

impl SpeechRate {
    /// Measures the fixed reference phrase over its voiced utterance interval.
    ///
    /// start_offset_ms is the speech-onset offset and end_offset_ms is the
    /// end of the final spoken word. Both offsets must refer to the same
    /// capture session. Pass the expected reference phrase word count, not the
    /// recognizer's output word count: transcription errors must not change
    /// the speaking-rate measurement.
    pub fn from_utterance_timing(
        reference_word_count: u32,
        start_offset_ms: u64,
        end_offset_ms: u64,
    ) -> Result<Self, SpeechRateError> {
        if reference_word_count == 0 {
            return Err(SpeechRateError::EmptyReference);
        }
        let duration_ms = end_offset_ms
            .checked_sub(start_offset_ms)
            .filter(|duration| *duration > 0)
            .ok_or(SpeechRateError::InvalidTiming)?;

        let words_per_minute =
            f64::from(reference_word_count) * 60_000.0 / duration_ms as f64;

        Ok(Self {
            reference_word_count,
            duration_ms,
            words_per_minute,
        })
    }

    /// Number of words in the known reference phrase.
    pub const fn reference_word_count(&self) -> u32 {
        self.reference_word_count
    }

    /// Elapsed milliseconds between speech onset and the final spoken word.
    pub const fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    /// Measured rate in words per minute.
    pub const fn words_per_minute(&self) -> f64 {
        self.words_per_minute
    }

    /// Measures one fixed-phrase attempt from recognizer transcript timing.
    ///
    /// Every segment must belong to the same capture attempt and use the same
    /// monotonic millisecond timebase. The earliest segment start and latest
    /// segment end are used so overlapping partial/final recognizer updates
    /// do not double-count duration. The expected reference phrase word count
    /// is used; recognised transcript text is never counted.
    pub fn from_transcript_segments(
        reference_word_count: u32,
        segments_for_single_attempt: &[TranscriptSegment],
    ) -> Result<Self, SpeechRateError> {
        if segments_for_single_attempt.is_empty() {
            return Err(SpeechRateError::EmptySegments);
        }

        let mut earliest_start_ms = u64::MAX;
        let mut latest_end_ms = 0_u64;

        for segment in segments_for_single_attempt {
            let start_ms = segment
                .start_offset_ms()
                .ok_or(SpeechRateError::MissingSegmentTiming)?;
            let end_ms = segment
                .end_offset_ms()
                .ok_or(SpeechRateError::MissingSegmentTiming)?;
            earliest_start_ms = earliest_start_ms.min(start_ms);
            latest_end_ms = latest_end_ms.max(end_ms);
        }

        Self::from_utterance_timing(
            reference_word_count,
            earliest_start_ms,
            latest_end_ms,
        )
    }

    /// Marks this normal-speed attempt as the speaker-specific baseline.
    pub fn normal_baseline(self) -> PaceAssessment {
        PaceAssessment {
            requested_label: PaceLabel::Normal,
            outcome: PaceOutcome::Baseline,
            measured_words_per_minute: self.words_per_minute,
            baseline_words_per_minute: Some(self.words_per_minute),
            deviation_percent: Some(0.0),
        }
    }

    /// Compares a slow or fast attempt with this same speaker's normal baseline.
    ///
    /// A 15% or greater change in the requested direction is considered a
    /// distinct pace. Smaller changes and changes in the wrong direction are
    /// reported as inconclusive, never silently promoted to a successful trial.
    pub fn compare_to_baseline(
        self,
        requested_label: PaceLabel,
        normal_baseline: &Self,
    ) -> Result<PaceAssessment, SpeechRateError> {
        if requested_label == PaceLabel::Normal {
            return Err(SpeechRateError::NormalIsBaseline);
        }
        if self.reference_word_count != normal_baseline.reference_word_count {
            return Err(SpeechRateError::ReferenceWordCountMismatch);
        }

        let deviation_percent = ((self.words_per_minute
            - normal_baseline.words_per_minute)
            / normal_baseline.words_per_minute)
            * 100.0;
        // Compare integer durations to make the 15% boundary deterministic.
        // The same reference word count is required, so WPM ratios are the
        // inverse of utterance-duration ratios.
        let baseline_duration = u128::from(normal_baseline.duration_ms);
        let attempt_duration = u128::from(self.duration_ms);
        let threshold_percent = u128::from(MIN_PACE_DIFFERENCE_PERCENT);
        let scale = 100_u128;
        let target_met = match requested_label {
            PaceLabel::Normal => false,
            PaceLabel::Slow => {
                attempt_duration * (scale - threshold_percent)
                    >= baseline_duration * scale
            }
            PaceLabel::Fast => {
                baseline_duration * scale
                    >= attempt_duration * (scale + threshold_percent)
            }
        };

        Ok(PaceAssessment {
            requested_label,
            outcome: if target_met {
                PaceOutcome::TargetMet
            } else {
                PaceOutcome::Inconclusive
            },
            measured_words_per_minute: self.words_per_minute,
            baseline_words_per_minute: Some(normal_baseline.words_per_minute),
            deviation_percent: Some(deviation_percent),
        })
    }
}

/// A labelled speaking-rate result, including its comparison with normal pace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaceAssessment {
    requested_label: PaceLabel,
    outcome: PaceOutcome,
    measured_words_per_minute: f64,
    baseline_words_per_minute: Option<f64>,
    deviation_percent: Option<f64>,
}

impl PaceAssessment {
    /// The pace instruction used for this attempt.
    pub const fn requested_label(&self) -> PaceLabel {
        self.requested_label
    }

    /// Whether this is the baseline, a successful comparison, or inconclusive.
    pub const fn outcome(&self) -> PaceOutcome {
        self.outcome
    }

    /// Measured words per minute for this attempt.
    pub const fn measured_words_per_minute(&self) -> f64 {
        self.measured_words_per_minute
    }

    /// Normal baseline words per minute, if a comparison was performed.
    pub const fn baseline_words_per_minute(&self) -> Option<f64> {
        self.baseline_words_per_minute
    }

    /// Percentage difference from the speaker's normal baseline.
    pub const fn deviation_percent(&self) -> Option<f64> {
        self.deviation_percent
    }
}
