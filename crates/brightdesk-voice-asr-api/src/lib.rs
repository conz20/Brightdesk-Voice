#![forbid(unsafe_code)]

//! Provider-neutral contracts for local Brightdesk speech recognition.
//!
//! This crate defines data formats, capabilities, typed errors, transcript
//! events, and the worker-thread recognizer interface. It does not capture
//! audio, load models, access the network, or store transcripts.
//!
//! Callers must invoke recognizer methods from a dedicated worker thread.
//! Never run validation, model inference, or transcript handling in an audio
//! device callback. Audio callback code should only copy into bounded,
//! preallocated storage and signal the worker.

use std::fmt;
use std::time::Duration;

/// Version of the provider-neutral recognizer contract.
pub const ASR_API_VERSION: u16 = 1;
/// The largest sample payload accepted in one recognition chunk (4 MiB).
pub const MAX_AUDIO_CHUNK_BYTES: usize = 4 * 1024 * 1024;
/// Lower supported bound for a PCM audio format.
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
/// Upper supported bound for a PCM audio format.
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
/// Maximum number of interleaved PCM channels accepted by this API.
pub const MAX_AUDIO_CHANNELS: u16 = 8;

/// Stable machine-readable kinds for errors returned by this contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecognitionErrorKind {
    InvalidAudioFormat,
    InvalidAudioChunk,
    AudioChunkTooLarge,
    InvalidLanguageTag,
    InvalidConfiguration,
    InvalidTranscript,
    UnsupportedMode,
    UnsupportedAudioFormat,
    UnsupportedLanguageIdentification,
    UnsupportedLanguage,
    UnsupportedFeature,
    SessionAlreadyActive,
    SessionNotActive,
    InputAlreadyFinished,
    ModelUnavailable,
    ProviderFailure,
    Cancelled,
    ResourceExhausted,
}

/// An error that deliberately excludes audio samples and transcript text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecognitionError {
    kind: RecognitionErrorKind,
    message: &'static str,
}

impl RecognitionError {
    /// Create an error with a stable kind and non-sensitive static message.
    pub const fn new(kind: RecognitionErrorKind, message: &'static str) -> Self {
        Self { kind, message }
    }

    /// Return the stable machine-readable error kind.
    pub const fn kind(&self) -> RecognitionErrorKind {
        self.kind
    }

    /// Return a non-sensitive diagnostic message.
    pub const fn message(&self) -> &'static str {
        self.message
    }
}

impl fmt::Display for RecognitionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message)
    }
}

impl std::error::Error for RecognitionError {}

/// PCM sample-rate and interleaved channel-count metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AudioFormat {
    sample_rate_hz: u32,
    channels: u16,
}

impl AudioFormat {
    /// Create a supported PCM format: 8 kHz–192 kHz and one to eight channels.
    pub fn new(sample_rate_hz: u32, channels: u16) -> Result<Self, RecognitionError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
            || !(1..=MAX_AUDIO_CHANNELS).contains(&channels)
        {
            return Err(RecognitionError::new(
                RecognitionErrorKind::InvalidAudioFormat,
                "The audio sample rate or channel count is outside the supported range.",
            ));
        }

        Ok(Self {
            sample_rate_hz,
            channels,
        })
    }

    /// Return the sample rate in samples per second.
    pub const fn sample_rate_hz(self) -> u32 {
        self.sample_rate_hz
    }

    /// Return the interleaved channel count.
    pub const fn channels(self) -> u16 {
        self.channels
    }
}

/// A borrowed, bounded block of interleaved f32 PCM samples.
///
/// The samples are never copied or retained by this value. Construct and
/// consume chunks on the recognition worker, not inside a device callback.
#[derive(Clone, Copy, Debug)]
pub struct AudioChunk<'a> {
    samples: &'a [f32],
    format: AudioFormat,
    sequence_number: u64,
    timestamp: Duration,
}

impl<'a> AudioChunk<'a> {
    /// Validate a borrowed PCM block before passing it to a recognizer.
    pub fn new(
        samples: &'a [f32],
        format: AudioFormat,
        sequence_number: u64,
        timestamp: Duration,
    ) -> Result<Self, RecognitionError> {
        let byte_length = samples
            .len()
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or_else(|| {
                RecognitionError::new(
                    RecognitionErrorKind::AudioChunkTooLarge,
                    "The audio chunk is larger than the permitted limit.",
                )
            })?;

        if byte_length > MAX_AUDIO_CHUNK_BYTES {
            return Err(RecognitionError::new(
                RecognitionErrorKind::AudioChunkTooLarge,
                "The audio chunk is larger than the permitted limit.",
            ));
        }

        if samples.is_empty()
            || samples.len() % usize::from(format.channels()) != 0
            || samples.iter().any(|sample| !sample.is_finite())
        {
            return Err(RecognitionError::new(
                RecognitionErrorKind::InvalidAudioChunk,
                "The audio chunk is empty, misaligned, or contains a non-finite sample.",
            ));
        }

        Ok(Self {
            samples,
            format,
            sequence_number,
            timestamp,
        })
    }

    /// Return the original borrowed PCM samples.
    pub const fn samples(&self) -> &'a [f32] {
        self.samples
    }

    /// Return the audio format for this chunk.
    pub const fn format(&self) -> AudioFormat {
        self.format
    }

    /// Return the caller-provided monotonically increasing sequence number.
    pub const fn sequence_number(&self) -> u64 {
        self.sequence_number
    }

    /// Return the capture timestamp on the caller's monotonic clock.
    pub const fn timestamp(&self) -> Duration {
        self.timestamp
    }

    /// Return the number of complete sample frames in this chunk.
    pub fn frame_count(&self) -> usize {
        self.samples.len() / usize::from(self.format.channels())
    }
}

/// Recognition mode offered by a model adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecognitionMode {
    /// Incremental recognition that may emit partial transcript updates.
    Streaming,
    /// Recognition of a completed utterance or audio segment.
    Utterance,
}

/// Select automatic language identification or one explicit BCP 47 tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LanguageSelection {
    /// Let a capable recognizer determine the spoken language.
    Automatic,
    /// Pin recognition to a caller-selected BCP 47 language tag.
    Fixed(String),
}

impl LanguageSelection {
    /// Create a fixed language selection.
    ///
    /// This checks conservative BCP 47 subtag syntax. The tag must also be
    /// present in Brightdesk's reviewed language registry before use.
    pub fn fixed(tag: impl Into<String>) -> Result<Self, RecognitionError> {
        let tag = tag.into();
        if !has_language_tag_syntax(&tag) {
            return Err(RecognitionError::new(
                RecognitionErrorKind::InvalidLanguageTag,
                "The language tag is not in the supported BCP 47 syntax.",
            ));
        }
        Ok(Self::Fixed(tag))
    }

    /// Return the fixed language tag, or None for automatic identification.
    pub fn language_tag(&self) -> Option<&str> {
        match self {
            Self::Automatic => None,
            Self::Fixed(tag) => Some(tag),
        }
    }
}

fn has_language_tag_syntax(tag: &str) -> bool {
    if tag.is_empty() || tag.len() > 255 || !tag.is_ascii() {
        return false;
    }

    let mut subtags = tag.split('-');
    let Some(primary) = subtags.next() else {
        return false;
    };

    if !(2..=8).contains(&primary.len())
        || !primary.bytes().all(|byte| byte.is_ascii_alphabetic())
    {
        return false;
    }

    subtags.all(|subtag| {
        (1..=8).contains(&subtag.len())
            && subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

/// Requested behavior for one recognition session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecognitionConfig {
    mode: RecognitionMode,
    language: LanguageSelection,
    partial_results: bool,
    punctuation: bool,
}

impl RecognitionConfig {
    /// Create a configuration with optional features disabled by default.
    pub fn new(mode: RecognitionMode, language: LanguageSelection) -> Self {
        Self {
            mode,
            language,
            partial_results: false,
            punctuation: false,
        }
    }

    /// Request partial transcript updates from a streaming recognizer.
    pub fn with_partial_results(mut self, enabled: bool) -> Self {
        self.partial_results = enabled;
        self
    }

    /// Request punctuation from a recognizer that advertises this capability.
    pub fn with_punctuation(mut self, enabled: bool) -> Self {
        self.punctuation = enabled;
        self
    }

    /// Return the requested recognition mode.
    pub const fn mode(&self) -> RecognitionMode {
        self.mode
    }

    /// Return the selected language behavior.
    pub fn language(&self) -> &LanguageSelection {
        &self.language
    }

    /// Return whether partial transcript updates were requested.
    pub const fn partial_results(&self) -> bool {
        self.partial_results
    }

    /// Return whether punctuation was requested.
    pub const fn punctuation(&self) -> bool {
        self.punctuation
    }
}

/// Capabilities declared by one concrete recognizer/model adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecognizerCapabilities {
    supported_modes: Vec<RecognitionMode>,
    sample_rates_hz: Vec<u32>,
    channel_counts: Vec<u16>,
    language_identification: bool,
    supported_language_tags: Vec<String>,
    partial_results: bool,
    punctuation: bool,
}

impl RecognizerCapabilities {
    /// Describe modes, PCM formats, and optional recognition features.
    pub fn new(
        supported_modes: Vec<RecognitionMode>,
        sample_rates_hz: Vec<u32>,
        channel_counts: Vec<u16>,
        language_identification: bool,
        partial_results: bool,
        punctuation: bool,
    ) -> Self {
        Self {
            supported_modes,
            sample_rates_hz,
            channel_counts,
            language_identification,
            supported_language_tags: Vec::new(),
            partial_results,
            punctuation,
        }
    }

    /// Declare the exact BCP 47 tags this recognizer can process.
    ///
    /// Tags are preserved as supplied, but duplicates are rejected without
    /// regard to case. An empty list means no fixed language is advertised.
    pub fn with_supported_language_tags(
        mut self,
        tags: Vec<String>,
    ) -> Result<Self, RecognitionError> {
        let mut seen = Vec::with_capacity(tags.len());
        for tag in &tags {
            if !has_language_tag_syntax(tag) {
                return Err(RecognitionError::new(
                    RecognitionErrorKind::InvalidLanguageTag,
                    "The recognizer capability contains an invalid BCP 47 language tag.",
                ));
            }

            if seen
                .iter()
                .any(|known: &String| known.eq_ignore_ascii_case(tag))
            {
                return Err(RecognitionError::new(
                    RecognitionErrorKind::InvalidConfiguration,
                    "The recognizer capability contains duplicate language tags.",
                ));
            }
            seen.push(tag.clone());
        }

        self.supported_language_tags = tags;
        Ok(self)
    }

    /// Check a requested session before any model work begins.
    pub fn validate(
        &self,
        config: &RecognitionConfig,
        format: AudioFormat,
    ) -> Result<(), RecognitionError> {
        if !self.supported_modes.contains(&config.mode) {
            return Err(RecognitionError::new(
                RecognitionErrorKind::UnsupportedMode,
                "The selected recognizer does not support this recognition mode.",
            ));
        }

        if !self.sample_rates_hz.contains(&format.sample_rate_hz())
            || !self.channel_counts.contains(&format.channels())
        {
            return Err(RecognitionError::new(
                RecognitionErrorKind::UnsupportedAudioFormat,
                "The selected recognizer does not support this audio format.",
            ));
        }

        match &config.language {
            LanguageSelection::Automatic
                if !self.language_identification || self.supported_language_tags.is_empty() => {
                return Err(RecognitionError::new(
                    RecognitionErrorKind::UnsupportedLanguageIdentification,
                    "The selected recognizer cannot identify the spoken language automatically.",
                ));
            }
            LanguageSelection::Fixed(tag) if !has_language_tag_syntax(tag) => {
                return Err(RecognitionError::new(
                    RecognitionErrorKind::InvalidLanguageTag,
                    "The selected language tag is not in the supported BCP 47 syntax.",
                ));
            }
            LanguageSelection::Fixed(tag)
                if !self.supports_language_tag(tag) =>
            {
                return Err(RecognitionError::new(
                    RecognitionErrorKind::UnsupportedLanguage,
                    "The selected recognizer does not advertise support for this language.",
                ));
            }
            _ => {}
        }

        if config.partial_results
            && (config.mode != RecognitionMode::Streaming || !self.partial_results)
        {
            return Err(RecognitionError::new(
                RecognitionErrorKind::UnsupportedFeature,
                "Partial results are not supported by this recognizer configuration.",
            ));
        }

        if config.punctuation && !self.punctuation {
            return Err(RecognitionError::new(
                RecognitionErrorKind::UnsupportedFeature,
                "Punctuation is not supported by this recognizer.",
            ));
        }

        Ok(())
    }

    /// Return the supported recognition modes.
    pub fn supported_modes(&self) -> &[RecognitionMode] {
        &self.supported_modes
    }

    /// Return the supported sample rates in hertz.
    pub fn sample_rates_hz(&self) -> &[u32] {
        &self.sample_rates_hz
    }

    /// Return the supported interleaved channel counts.
    pub fn channel_counts(&self) -> &[u16] {
        &self.channel_counts
    }

    /// Check whether this recognizer explicitly advertises a valid BCP 47 tag.
    pub fn supports_language_tag(&self, tag: &str) -> bool {
        has_language_tag_syntax(tag)
            && self
                .supported_language_tags
                .iter()
                .any(|known| known.eq_ignore_ascii_case(tag))
    }

    /// Validate language metadata on a result before exposing it to a product.
    ///
    /// A missing language tag is allowed when the recognizer cannot make a
    /// reliable per-result identification. A reported tag must be valid and
    /// explicitly advertised by this recognizer.
    pub fn validate_event(&self, event: &RecognitionEvent) -> Result<(), RecognitionError> {
        let language_tag = match event {
            RecognitionEvent::Partial { language_tag, .. } => language_tag.as_deref(),
            RecognitionEvent::Final(segment) => segment.language_tag(),
            RecognitionEvent::Completed => None,
        };

        let Some(tag) = language_tag else {
            return Ok(());
        };

        if !has_language_tag_syntax(tag) {
            return Err(RecognitionError::new(
                RecognitionErrorKind::InvalidLanguageTag,
                "The recognizer result contains an invalid BCP 47 language tag.",
            ));
        }

        if !self.supports_language_tag(tag) {
            return Err(RecognitionError::new(
                RecognitionErrorKind::UnsupportedLanguage,
                "The recognizer result reports a language outside its declared capabilities.",
            ));
        }

        Ok(())
    }

    /// Return the exact BCP 47 language tags advertised by this recognizer.
    pub fn supported_language_tags(&self) -> &[String] {
        &self.supported_language_tags
    }

    /// Return whether automatic language identification is supported.
    pub const fn supports_language_identification(&self) -> bool {
        self.language_identification
    }

    /// Return whether partial transcript updates are supported.
    pub const fn supports_partial_results(&self) -> bool {
        self.partial_results
    }

    /// Return whether punctuation is supported.
    pub const fn supports_punctuation(&self) -> bool {
        self.punctuation
    }
}

/// A completed recognition segment with Unicode transcript text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TranscriptSegment {
    sequence_number: u64,
    text: String,
    start: Duration,
    end: Duration,
    language_tag: Option<String>,
}

impl TranscriptSegment {
    /// Create a final segment with validated text and time boundaries.
    pub fn new(
        sequence_number: u64,
        text: String,
        start: Duration,
        end: Duration,
        language_tag: Option<String>,
    ) -> Result<Self, RecognitionError> {
        if text.trim().is_empty()
            || end < start
            || language_tag
                .as_deref()
                .is_some_and(|tag| !has_language_tag_syntax(tag))
        {
            return Err(RecognitionError::new(
                RecognitionErrorKind::InvalidTranscript,
                "The transcript segment has invalid text, language metadata, or timestamps.",
            ));
        }

        Ok(Self {
            sequence_number,
            text,
            start,
            end,
            language_tag,
        })
    }

    /// Return the segment sequence number.
    pub const fn sequence_number(&self) -> u64 {
        self.sequence_number
    }

    /// Return the exact Unicode transcript text without normalisation.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Return the segment start offset relative to the session.
    pub const fn start(&self) -> Duration {
        self.start
    }

    /// Return the segment end offset relative to the session.
    pub const fn end(&self) -> Duration {
        self.end
    }

    /// Return the optional BCP 47 language tag.
    pub fn language_tag(&self) -> Option<&str> {
        self.language_tag.as_deref()
    }
}

/// Output emitted by a recognizer on its worker thread.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecognitionEvent {
    /// Replace the current partial transcript with this revision.
    Partial {
        revision: u64,
        text: String,
        language_tag: Option<String>,
    },
    /// A stable, timestamped transcript segment.
    Final(TranscriptSegment),
    /// The recognizer has finished producing events for this session.
    Completed,
}

/// Provider-neutral interface implemented by each local ASR adapter.
///
/// Implementations must not access the network or download models. Model files
/// must already be present and integrity-checked before a session starts.
/// Methods are called from a dedicated worker, never from the audio callback.
/// The finish method closes input but may still leave final events to be polled.
/// The cancel method must safely discard pending work; reset returns the
/// adapter to its idle state so another session can start.
pub trait SpeechRecognizer: Send {
    /// Return the recognizer's immutable capability declaration.
    fn capabilities(&self) -> &RecognizerCapabilities;

    /// Start a new session using a validated configuration and audio format.
    fn start(
        &mut self,
        config: RecognitionConfig,
        format: AudioFormat,
    ) -> Result<(), RecognitionError>;

    /// Submit one borrowed audio chunk from the worker thread.
    fn push_audio(&mut self, chunk: AudioChunk<'_>) -> Result<(), RecognitionError>;

    /// Signal that no more audio will arrive for this session.
    fn finish(&mut self) -> Result<(), RecognitionError>;

    /// Cancel the current session and discard unfinished recognition work.
    fn cancel(&mut self) -> Result<(), RecognitionError>;

    /// Return the next available transcript event without waiting.
    fn poll_event(&mut self) -> Result<Option<RecognitionEvent>, RecognitionError>;

    /// Release session state and return the recognizer to idle.
    fn reset(&mut self) -> Result<(), RecognitionError>;
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn audio_format_getters_return_constructor_values() {
        let format = AudioFormat::new(44_100, 2).unwrap();
        assert_eq!(format.sample_rate_hz(), 44_100);
        assert_eq!(format.channels(), 2);
    }

    #[test]
    fn fixed_language_tags_keep_their_original_casing() {
        let language = LanguageSelection::fixed("zh-Hant-TW").unwrap();
        assert_eq!(language.language_tag(), Some("zh-Hant-TW"));
    }
}
