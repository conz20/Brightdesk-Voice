//! Provider-neutral mapping from revisable recognizer lines to Brightdesk transcript segments.
//!
//! Streaming providers may revise an incomplete line several times before
//! marking it complete. This mapper gives each provider line a stable segment
//! ID, increments its revision, and assigns a separate monotonically increasing
//! event sequence. It retains IDs and revision counters only, never transcript
//! text or audio.

use crate::{LanguageTag, RecognitionError, SegmentFinality, TranscriptSegment};
use std::collections::HashMap;

/// Maximum number of distinct transcript lines retained by one session.
pub const MAX_STREAMING_TRANSCRIPT_LINES: usize = 4_096;

/// Maximum UTF-8 transcript text bytes accepted for one line.
pub const MAX_STREAMING_LINE_TEXT_BYTES: usize = 16_384;

/// A copied, content-bearing line update returned by a streaming recognizer.
///
/// The caller must copy text from any provider-owned buffer before constructing
/// this value. The mapper consumes the text and returns Brightdesk segments;
/// it does not retain the text after the call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingLineUpdate {
    provider_line_id: u64,
    text: String,
    is_new: bool,
    is_updated: bool,
    is_complete: bool,
    language: Option<LanguageTag>,
    start_offset_ms: Option<u64>,
    end_offset_ms: Option<u64>,
}

impl StreamingLineUpdate {
    /// Creates one provider line update. The mapper validates text bounds,
    /// segment timing, revision order, and post-final immutability.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        provider_line_id: u64,
        text: impl Into<String>,
        is_new: bool,
        is_updated: bool,
        is_complete: bool,
        language: Option<LanguageTag>,
        start_offset_ms: Option<u64>,
        end_offset_ms: Option<u64>,
    ) -> Self {
        Self {
            provider_line_id,
            text: text.into(),
            is_new,
            is_updated,
            is_complete,
            language,
            start_offset_ms,
            end_offset_ms,
        }
    }

    /// Stable identifier supplied by the recognizer for this transcript line.
    pub const fn provider_line_id(&self) -> u64 {
        self.provider_line_id
    }
}

/// Maps provider line identities onto Brightdesk segment IDs/revisions.
#[derive(Debug, Default)]
pub struct StreamingTranscriptMapper {
    lines: HashMap<u64, LineState>,
    next_sequence: u64,
}

#[derive(Debug, Default)]
struct LineState {
    segment_id: String,
    revision: u32,
    is_final: bool,
}

impl StreamingTranscriptMapper {
    /// Creates an empty mapper for one recognition session.
    pub fn new() -> Self {
        Self::default()
    }

    /// Maps line changes into Brightdesk transcript updates.
    ///
    /// When `final_pass` is true, every not-yet-final line is emitted as final,
    /// even if the provider's dirty flag is false. Call this only after the
    /// provider has stopped its stream and drained final audio.
    pub fn ingest(
        &mut self,
        updates: &[StreamingLineUpdate],
        final_pass: bool,
    ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
        if updates.len() > MAX_STREAMING_TRANSCRIPT_LINES {
            return Err(RecognitionError::ResourceLimitExceeded);
        }

        let mut seen = HashMap::new();
        seen.try_reserve(updates.len())
            .map_err(|_| RecognitionError::ResourceLimitExceeded)?;

        let mut output = Vec::new();
        output
            .try_reserve(updates.len())
            .map_err(|_| RecognitionError::ResourceLimitExceeded)?;

        for update in updates {
            if !seen.insert(update.provider_line_id, ()).is_none() {
                return Err(RecognitionError::ResourceLimitExceeded);
            }

            let is_new_line = !self.lines.contains_key(&update.provider_line_id);
            if !is_new_line && !update.is_updated && !update.is_complete && !final_pass {
                continue;
            }
            if is_new_line
                && !update.is_new
                && !update.is_updated
                && !update.is_complete
                && !final_pass
            {
                continue;
            }
            if update.text.len() > MAX_STREAMING_LINE_TEXT_BYTES {
                return Err(RecognitionError::TranscriptTooLarge);
            }

            if is_new_line {
                if self.lines.len() >= MAX_STREAMING_TRANSCRIPT_LINES {
                    return Err(RecognitionError::ResourceLimitExceeded);
                }
                self.lines
                    .try_reserve(1)
                    .map_err(|_| RecognitionError::ResourceLimitExceeded)?;
            }

            let state = self.lines.entry(update.provider_line_id).or_default();
            if state.is_final {
                if update.is_updated || update.is_new {
                    return Err(RecognitionError::TranscriptAfterFinality);
                }
                continue;
            }

            let is_final = update.is_complete || final_pass;
            if update.text.is_empty() {
                if is_final {
                    state.is_final = true;
                }
                continue;
            }

            let revision = state
                .revision
                .checked_add(1)
                .filter(|value| *value > 0)
                .ok_or(RecognitionError::ResourceLimitExceeded)?;
            let sequence = self
                .next_sequence
                .checked_add(1)
                .filter(|value| *value > 0)
                .ok_or(RecognitionError::ResourceLimitExceeded)?;

            if state.segment_id.is_empty() {
                state.segment_id = format!("line-{:016x}", update.provider_line_id);
            }

            let segment = TranscriptSegment::try_new_with_identity(
                sequence,
                state.segment_id.clone(),
                revision,
                update.text.clone(),
                update.language.clone(),
                if is_final {
                    SegmentFinality::Final
                } else {
                    SegmentFinality::Partial
                },
                update.start_offset_ms,
                update.end_offset_ms,
            )?;

            state.revision = revision;
            state.is_final = is_final;
            self.next_sequence = sequence;
            output.push(segment);
        }

        Ok(output)
    }

    /// Number of distinct provider lines observed in this session.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Last event sequence assigned by this mapper.
    pub const fn last_sequence(&self) -> u64 {
        self.next_sequence
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(
        id: u64,
        text: &str,
        is_new: bool,
        is_updated: bool,
        is_complete: bool,
    ) -> StreamingLineUpdate {
        StreamingLineUpdate::new(
            id,
            text,
            is_new,
            is_updated,
            is_complete,
            Some(LanguageTag::parse("en").unwrap()),
            Some(0),
            Some(250),
        )
    }

    #[test]
    fn revisions_keep_segment_identity_and_assign_a_separate_event_sequence() {
        let mut mapper = StreamingTranscriptMapper::new();

        let first = mapper
            .ingest(&[update(77, "good", true, true, false)], false)
            .unwrap();
        let second = mapper
            .ingest(&[update(77, "good morning", false, true, false)], false)
            .unwrap();
        let final_update = mapper
            .ingest(&[update(77, "good morning", false, true, true)], false)
            .unwrap();

        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
        assert_eq!(final_update.len(), 1);
        assert_eq!(first[0].segment_id(), "line-000000000000004d");
        assert_eq!(second[0].segment_id(), first[0].segment_id());
        assert_eq!(final_update[0].segment_id(), first[0].segment_id());
        assert_eq!(
            (
                first[0].revision(),
                second[0].revision(),
                final_update[0].revision()
            ),
            (1, 2, 3)
        );
        assert_eq!(
            (
                first[0].sequence_number(),
                second[0].sequence_number(),
                final_update[0].sequence_number()
            ),
            (1, 2, 3)
        );
        assert_eq!(first[0].finality(), SegmentFinality::Partial);
        assert_eq!(final_update[0].finality(), SegmentFinality::Final);
        assert_eq!(mapper.last_sequence(), 3);
    }

    #[test]
    fn independent_lines_get_independent_ids_and_global_sequence_order() {
        let mut mapper = StreamingTranscriptMapper::new();
        let segments = mapper
            .ingest(
                &[
                    update(10, "first", true, true, false),
                    update(20, "second", true, true, false),
                ],
                false,
            )
            .unwrap();

        assert_eq!(segments.len(), 2);
        assert_ne!(segments[0].segment_id(), segments[1].segment_id());
        assert_eq!(segments[0].sequence_number(), 1);
        assert_eq!(segments[1].sequence_number(), 2);
    }

    #[test]
    fn clean_unchanged_updates_are_suppressed() {
        let mut mapper = StreamingTranscriptMapper::new();
        mapper
            .ingest(&[update(5, "one", true, true, false)], false)
            .unwrap();
        let unchanged = mapper
            .ingest(&[update(5, "one", false, false, false)], false)
            .unwrap();
        assert!(unchanged.is_empty());
        assert_eq!(mapper.last_sequence(), 1);
    }

    #[test]
    fn completion_is_emitted_even_when_text_dirty_flag_is_false() {
        let mut mapper = StreamingTranscriptMapper::new();
        mapper
            .ingest(&[update(8, "complete me", true, true, false)], false)
            .unwrap();

        let final_update = mapper
            .ingest(&[update(8, "complete me", false, false, true)], false)
            .unwrap();
        assert_eq!(final_update.len(), 1);
        assert_eq!(final_update[0].revision(), 2);
        assert_eq!(final_update[0].finality(), SegmentFinality::Final);
    }

    #[test]
    fn final_pass_commits_incomplete_lines_even_without_dirty_flags() {
        let mut mapper = StreamingTranscriptMapper::new();
        mapper
            .ingest(&[update(9, "ready", true, true, false)], false)
            .unwrap();

        let final_update = mapper
            .ingest(&[update(9, "ready", false, false, false)], true)
            .unwrap();
        assert_eq!(final_update.len(), 1);
        assert_eq!(final_update[0].revision(), 2);
        assert_eq!(final_update[0].finality(), SegmentFinality::Final);
    }

    #[test]
    fn finalized_lines_cannot_be_revised() {
        let mut mapper = StreamingTranscriptMapper::new();
        mapper
            .ingest(&[update(4, "done", true, true, true)], false)
            .unwrap();

        let error = mapper
            .ingest(&[update(4, "changed", false, true, false)], false)
            .unwrap_err();
        assert_eq!(error, RecognitionError::TranscriptAfterFinality);
    }

    #[test]
    fn empty_final_lines_close_without_inserting_empty_text() {
        let mut mapper = StreamingTranscriptMapper::new();
        let empty = mapper
            .ingest(&[update(2, "", true, true, true)], false)
            .unwrap();
        assert!(empty.is_empty());
        assert_eq!(mapper.line_count(), 1);
        assert!(mapper
            .ingest(&[update(2, "late", false, true, false)], false)
            .is_err());
    }

    #[test]
    fn text_and_line_count_are_bounded() {
        let mut mapper = StreamingTranscriptMapper::new();
        let oversized = "x".repeat(MAX_STREAMING_LINE_TEXT_BYTES + 1);
        assert_eq!(
            mapper.ingest(&[update(1, &oversized, true, true, false)], false),
            Err(RecognitionError::TranscriptTooLarge)
        );

        let mut too_many = Vec::new();
        for id in 0..=MAX_STREAMING_TRANSCRIPT_LINES as u64 {
            too_many.push(update(id, "x", true, true, false));
        }
        assert_eq!(
            mapper.ingest(&too_many, false),
            Err(RecognitionError::ResourceLimitExceeded)
        );
    }

    #[test]
    fn rejects_invalid_transcript_timing() {
        let invalid =
            StreamingLineUpdate::new(1, "bad", true, true, false, None, Some(10), Some(2));
        let error = StreamingTranscriptMapper::new()
            .ingest(&[invalid], false)
            .unwrap_err();
        assert_eq!(error, RecognitionError::InvalidSegmentTiming);
    }
}
