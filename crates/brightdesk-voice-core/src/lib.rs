#![forbid(unsafe_code)]

//! Provider-neutral, local-only speech recognition contract for Brightdesk-Voice.
//! This crate defines types and boundaries only; it does not capture audio,
//! load model weights, perform inference, translate speech, or access a network.

pub mod dictation_button;
pub mod language_preferences;
pub mod model_pack_selection;

use std::collections::HashSet;
use std::fmt;

/// Maximum borrowed PCM payload accepted in one recognizer input chunk (4 MiB).
pub const MAX_AUDIO_CHUNK_BYTES: usize = 4 * 1024 * 1024;

/// A structurally valid regular BCP 47 language tag.
///
/// Case is normalised, but language identity is not rewritten: specific tags
/// such as `kmr`, `mhr`, `bxk`, and `gya` remain distinct from macrolanguages.
/// Registry membership and IANA Preferred-Value handling belong to the
/// IANA-backed Brightdesk language catalogue, not this syntax parser.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LanguageTag(String);

/// A structural language-tag parsing error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageTagError {
    /// Empty tag or a tag longer than the BCP 47 limit.
    InvalidLength,
    /// The primary language subtag is invalid.
    InvalidLanguageSubtag,
    /// A later subtag is invalid or in an invalid position.
    InvalidSubtag,
    /// A variant, extlang, or extension singleton is repeated.
    DuplicateSubtag,
    /// An extension singleton has no extension value.
    MissingExtensionValue,
    /// A private-use marker has no private-use value.
    MissingPrivateUseValue,
}

impl fmt::Display for LanguageTagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidLength => "language tag length is invalid",
            Self::InvalidLanguageSubtag => "primary language subtag is invalid",
            Self::InvalidSubtag => "language tag contains an invalid subtag",
            Self::DuplicateSubtag => "language tag repeats a subtag",
            Self::MissingExtensionValue => "extension singleton has no value",
            Self::MissingPrivateUseValue => "private-use marker has no value",
        })
    }
}

impl std::error::Error for LanguageTagError {}

impl LanguageTag {
    /// Parses and case-normalises a regular BCP 47 language tag.
    ///
    /// This performs structural syntax validation only. It does not claim that
    /// a tag is registered or that a selected model supports it.
    pub fn parse(value: &str) -> Result<Self, LanguageTagError> {
        if value.is_empty() || value.len() > 255 {
            return Err(LanguageTagError::InvalidLength);
        }
        let parts: Vec<&str> = value.split('-').collect();
        if parts.iter().any(|part| part.is_empty() || part.len() > 8) {
            return Err(LanguageTagError::InvalidSubtag);
        }
        let language = parts[0];
        if !is_ascii_alpha(language) || !(2..=8).contains(&language.len()) {
            return Err(LanguageTagError::InvalidLanguageSubtag);
        }

        let mut out = vec![language.to_ascii_lowercase()];
        let mut index = 1;

        // Up to three extlang subtags may follow a two- or three-letter
        // primary language subtag.
        if language.len() <= 3 {
            let mut seen = HashSet::new();
            let mut count = 0;
            while index < parts.len()
                && parts[index].len() == 3
                && is_ascii_alpha(parts[index])
                && count < 3
            {
                let subtag = parts[index].to_ascii_lowercase();
                if !seen.insert(subtag.clone()) {
                    return Err(LanguageTagError::DuplicateSubtag);
                }
                out.push(subtag);
                index += 1;
                count += 1;
            }
        }

        // Optional script.
        if index < parts.len() && parts[index].len() == 4 && is_ascii_alpha(parts[index]) {
            let mut script = parts[index].to_ascii_lowercase();
            script
                .get_mut(0..1)
                .expect("ASCII script")
                .make_ascii_uppercase();
            out.push(script);
            index += 1;
        }

        // Optional region.
        if index < parts.len() && is_region(parts[index]) {
            out.push(parts[index].to_ascii_uppercase());
            index += 1;
        }

        // Optional variants. Four-character variants must begin with a digit.
        let mut variants = HashSet::new();
        while index < parts.len() && is_variant(parts[index]) {
            let subtag = parts[index].to_ascii_lowercase();
            if !variants.insert(subtag.clone()) {
                return Err(LanguageTagError::DuplicateSubtag);
            }
            out.push(subtag);
            index += 1;
        }

        // Extensions: a singleton followed by at least one 2-8 character value.
        let mut singletons = HashSet::new();
        while index < parts.len()
            && parts[index].len() == 1
            && is_ascii_alphanumeric(parts[index])
            && !parts[index].eq_ignore_ascii_case("x")
        {
            let singleton = parts[index].to_ascii_lowercase();
            if !singletons.insert(singleton.clone()) {
                return Err(LanguageTagError::DuplicateSubtag);
            }
            out.push(singleton);
            index += 1;
            let value_start = index;
            while index < parts.len()
                && (2..=8).contains(&parts[index].len())
                && is_ascii_alphanumeric(parts[index])
            {
                out.push(parts[index].to_ascii_lowercase());
                index += 1;
            }
            if index == value_start {
                return Err(LanguageTagError::MissingExtensionValue);
            }
        }

        // Optional private-use sequence.
        if index < parts.len() && parts[index].eq_ignore_ascii_case("x") {
            out.push("x".to_owned());
            index += 1;
            let value_start = index;
            while index < parts.len()
                && (1..=8).contains(&parts[index].len())
                && is_ascii_alphanumeric(parts[index])
            {
                out.push(parts[index].to_ascii_lowercase());
                index += 1;
            }
            if index == value_start {
                return Err(LanguageTagError::MissingPrivateUseValue);
            }
        }

        if index != parts.len() {
            return Err(LanguageTagError::InvalidSubtag);
        }
        Ok(Self(out.join("-")))
    }

    /// Returns the case-normalised BCP 47 identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LanguageTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

fn is_ascii_alpha(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn is_ascii_alphanumeric(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn is_region(value: &str) -> bool {
    (value.len() == 2 && is_ascii_alpha(value))
        || (value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_variant(value: &str) -> bool {
    ((5..=8).contains(&value.len()) && is_ascii_alphanumeric(value))
        || (value.len() == 4
            && value.as_bytes()[0].is_ascii_digit()
            && is_ascii_alphanumeric(value))
}

/// Model-supported recognition mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecognitionMode {
    /// Incremental recognition that may emit partial transcript segments.
    Streaming,
    /// Recognition of a bounded phrase or utterance.
    Utterance,
    /// Recognition of a complete prepared audio item.
    Batch,
}

/// PCM sample representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PcmSampleFormat {
    /// 32-bit floating-point PCM samples.
    F32,
    /// Signed 16-bit integer PCM.
    I16,
}

/// PCM stream metadata. Audio samples are interleaved by channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioFormat {
    sample_rate_hz: u32,
    channel_count: u16,
    sample_format: PcmSampleFormat,
}

impl AudioFormat {
    /// Creates a format with a non-zero sample rate and channel count.
    pub fn new(
        sample_rate_hz: u32,
        channel_count: u16,
        sample_format: PcmSampleFormat,
    ) -> Result<Self, RecognitionError> {
        if sample_rate_hz == 0 || channel_count == 0 {
            return Err(RecognitionError::InvalidAudioFormat);
        }
        Ok(Self {
            sample_rate_hz,
            channel_count,
            sample_format,
        })
    }

    /// Returns the sample rate in hertz.
    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    /// Returns the number of interleaved channels.
    pub fn channel_count(&self) -> u16 {
        self.channel_count
    }

    /// Returns the PCM sample representation.
    pub fn sample_format(&self) -> PcmSampleFormat {
        self.sample_format
    }
}

/// Borrowed interleaved PCM samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PcmSamples<'a> {
    /// 32-bit floating-point PCM samples.
    F32(&'a [f32]),
    /// Signed 16-bit PCM.
    I16(&'a [i16]),
}

impl PcmSamples<'_> {
    fn format(&self) -> PcmSampleFormat {
        match self {
            Self::F32(_) => PcmSampleFormat::F32,
            Self::I16(_) => PcmSampleFormat::I16,
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::F32(v) => v.len(),
            Self::I16(v) => v.len(),
        }
    }
    fn finite(&self) -> bool {
        match self {
            Self::F32(v) => v.iter().all(|sample| sample.is_finite()),
            Self::I16(_) => true,
        }
    }
    fn byte_len(&self) -> Option<usize> {
        let bytes_per_sample = match self {
            Self::F32(_) => std::mem::size_of::<f32>(),
            Self::I16(_) => std::mem::size_of::<i16>(),
        };
        self.len().checked_mul(bytes_per_sample)
    }
}

/// A validated audio block borrowing samples from its caller.
///
/// This type does not copy, persist, log, or transmit audio data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioChunk<'a> {
    format: AudioFormat,
    samples: PcmSamples<'a>,
}

impl<'a> AudioChunk<'a> {
    /// Validates a non-empty, correctly aligned PCM block.
    pub fn new(format: AudioFormat, samples: PcmSamples<'a>) -> Result<Self, RecognitionError> {
        if samples.format() != format.sample_format {
            return Err(RecognitionError::SampleFormatMismatch);
        }
        let payload_bytes = samples
            .byte_len()
            .ok_or(RecognitionError::AudioChunkTooLarge)?;
        if payload_bytes > MAX_AUDIO_CHUNK_BYTES {
            return Err(RecognitionError::AudioChunkTooLarge);
        }
        if samples.len() == 0 {
            return Err(RecognitionError::EmptyAudioChunk);
        }
        if !samples
            .len()
            .is_multiple_of(usize::from(format.channel_count))
        {
            return Err(RecognitionError::AudioFrameAlignment);
        }
        if !samples.finite() {
            return Err(RecognitionError::NonFiniteSample);
        }
        Ok(Self { format, samples })
    }

    /// Returns the audio format.
    pub fn format(&self) -> AudioFormat {
        self.format
    }

    /// Returns the borrowed sample slice.
    pub fn samples(&self) -> PcmSamples<'a> {
        self.samples
    }

    /// Returns the number of complete interleaved frames.
    pub fn frame_count(&self) -> usize {
        self.samples.len() / usize::from(self.format.channel_count)
    }
}

/// Confidence as integer basis points from 0 through 10,000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Confidence(u16);

impl Confidence {
    /// Zero confidence.
    pub const ZERO: Self = Self(0);
    /// Maximum confidence.
    pub const MAX: Self = Self(10_000);

    /// Creates a confidence value in the inclusive range 0-10,000.
    pub fn from_basis_points(value: u16) -> Result<Self, RecognitionError> {
        if value > 10_000 {
            return Err(RecognitionError::InvalidConfidence);
        }
        Ok(Self(value))
    }

    /// Returns confidence in basis points.
    pub fn basis_points(self) -> u16 {
        self.0
    }
}

/// User-selected or automatically detected language preference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageSelection {
    /// Explicit user choice; model detection cannot override it.
    Selected(LanguageTag),
    /// Use model detection only when confidence and capabilities allow it.
    Automatic,
}

/// A model language-detection result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageDetection {
    tag: LanguageTag,
    confidence: Confidence,
}

impl LanguageDetection {
    /// Creates a language detection result.
    pub fn new(tag: LanguageTag, confidence: Confidence) -> Self {
        Self { tag, confidence }
    }
    /// Returns the detected language tag.
    pub fn tag(&self) -> &LanguageTag {
        &self.tag
    }
    /// Returns the detection confidence.
    pub fn confidence(&self) -> Confidence {
        self.confidence
    }
}

/// Result of applying language preference and detection confidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageResolution {
    /// The explicit user-selected language.
    UserSelected(LanguageTag),
    /// A sufficiently confident, model-supported detection.
    Detected(LanguageTag),
    /// Detection was missing, uncertain, or outside declared model coverage.
    NeedsUserSelection,
}

/// Immutable capabilities declared for one exact local recognizer model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecognizerCapabilities {
    model_id: String,
    model_version: String,
    supported_languages: Vec<LanguageTag>,
    modes: Vec<RecognitionMode>,
    sample_formats: Vec<PcmSampleFormat>,
    sample_rates_hz: Vec<u32>,
    channel_counts: Vec<u16>,
    supports_language_detection: bool,
    supports_code_switching: bool,
}

impl RecognizerCapabilities {
    /// Creates a validated capability record for local/offline inference.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        model_id: impl Into<String>,
        model_version: impl Into<String>,
        supported_languages: Vec<LanguageTag>,
        modes: Vec<RecognitionMode>,
        sample_formats: Vec<PcmSampleFormat>,
        sample_rates_hz: Vec<u32>,
        channel_counts: Vec<u16>,
        supports_language_detection: bool,
        supports_code_switching: bool,
        offline_execution: bool,
    ) -> Result<Self, RecognitionError> {
        let model_id = model_id.into();
        let model_version = model_version.into();
        if model_id.trim().is_empty()
            || model_version.trim().is_empty()
            || model_id.trim() != model_id
            || model_version.trim() != model_version
            || supported_languages.is_empty()
            || modes.is_empty()
            || sample_formats.is_empty()
            || sample_rates_hz.is_empty()
            || channel_counts.is_empty()
        {
            return Err(RecognitionError::InvalidCapabilities);
        }
        if !offline_execution {
            return Err(RecognitionError::RemoteRecognitionForbidden);
        }
        if has_duplicates(&supported_languages)
            || has_duplicates(&modes)
            || has_duplicates(&sample_formats)
            || has_duplicates(&sample_rates_hz)
            || has_duplicates(&channel_counts)
            || sample_rates_hz.contains(&0)
            || channel_counts.contains(&0)
        {
            return Err(RecognitionError::InvalidCapabilities);
        }
        Ok(Self {
            model_id,
            model_version,
            supported_languages,
            modes,
            sample_formats,
            sample_rates_hz,
            channel_counts,
            supports_language_detection,
            supports_code_switching,
        })
    }

    /// Returns the stable model identifier.
    pub fn model_id(&self) -> &str {
        &self.model_id
    }
    /// Returns the model version or immutable upstream revision.
    pub fn model_version(&self) -> &str {
        &self.model_version
    }
    /// Returns language identifiers declared by the model.
    pub fn supported_languages(&self) -> &[LanguageTag] {
        &self.supported_languages
    }
    /// Returns recognition modes declared by the model.
    pub fn modes(&self) -> &[RecognitionMode] {
        &self.modes
    }
    /// Returns supported PCM sample representations.
    pub fn sample_formats(&self) -> &[PcmSampleFormat] {
        &self.sample_formats
    }
    /// Returns supported sample rates in hertz.
    pub fn sample_rates_hz(&self) -> &[u32] {
        &self.sample_rates_hz
    }
    /// Returns supported channel counts.
    pub fn channel_counts(&self) -> &[u16] {
        &self.channel_counts
    }
    /// Returns whether language identification is available.
    pub fn supports_language_detection(&self) -> bool {
        self.supports_language_detection
    }
    /// Returns whether code-switching is declared.
    pub fn supports_code_switching(&self) -> bool {
        self.supports_code_switching
    }
    /// Returns true because remote-only capability records are rejected.
    pub fn offline_execution(&self) -> bool {
        true
    }

    /// Validates mode, format, language, and code-switching before session start.
    pub fn validate_request(&self, request: &RecognitionRequest) -> Result<(), RecognitionError> {
        if !self.modes.contains(&request.mode) {
            return Err(RecognitionError::UnsupportedMode);
        }
        if !self
            .sample_rates_hz
            .contains(&request.audio_format.sample_rate_hz)
        {
            return Err(RecognitionError::UnsupportedSampleRate);
        }
        if !self
            .channel_counts
            .contains(&request.audio_format.channel_count)
        {
            return Err(RecognitionError::UnsupportedChannelCount);
        }
        if !self
            .sample_formats
            .contains(&request.audio_format.sample_format)
        {
            return Err(RecognitionError::UnsupportedSampleFormat);
        }
        match &request.language {
            LanguageSelection::Selected(tag) if !self.supported_languages.contains(tag) => {
                return Err(RecognitionError::UnsupportedLanguage);
            }
            LanguageSelection::Automatic if !self.supports_language_detection => {
                return Err(RecognitionError::LanguageDetectionUnavailable);
            }
            _ => {}
        }
        if request.allow_code_switching && !self.supports_code_switching {
            return Err(RecognitionError::CodeSwitchingUnavailable);
        }
        Ok(())
    }

    /// Resolves a language without allowing detection to override explicit choice.
    ///
    /// Automatic detection is accepted only when confidence reaches the
    /// supplied threshold and the detected tag is declared by this model.
    pub fn resolve_language(
        &self,
        selection: &LanguageSelection,
        detection: Option<&LanguageDetection>,
        minimum_confidence: Confidence,
    ) -> LanguageResolution {
        match selection {
            LanguageSelection::Selected(tag) => LanguageResolution::UserSelected(tag.clone()),
            LanguageSelection::Automatic if !self.supports_language_detection => {
                LanguageResolution::NeedsUserSelection
            }
            LanguageSelection::Automatic => match detection {
                Some(value)
                    if value.confidence >= minimum_confidence
                        && self.supported_languages.contains(&value.tag) =>
                {
                    LanguageResolution::Detected(value.tag.clone())
                }
                _ => LanguageResolution::NeedsUserSelection,
            },
        }
    }

    /// Resolves language using the preference and confidence threshold in a request.
    pub fn resolve_request_language(
        &self,
        request: &RecognitionRequest,
        detection: Option<&LanguageDetection>,
    ) -> LanguageResolution {
        self.resolve_language(
            &request.language,
            detection,
            request.minimum_detection_confidence,
        )
    }
}

fn has_duplicates<T: Eq + std::hash::Hash>(values: &[T]) -> bool {
    let mut seen = HashSet::with_capacity(values.len());
    values.iter().any(|value| !seen.insert(value))
}

/// One recognition request for a local model session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecognitionRequest {
    audio_format: AudioFormat,
    mode: RecognitionMode,
    language: LanguageSelection,
    minimum_detection_confidence: Confidence,
    allow_code_switching: bool,
}

impl RecognitionRequest {
    /// Creates a request; call `RecognizerCapabilities::validate_request`
    /// before starting a session or handing it audio.
    pub fn new(
        audio_format: AudioFormat,
        mode: RecognitionMode,
        language: LanguageSelection,
        minimum_detection_confidence: Confidence,
        allow_code_switching: bool,
    ) -> Self {
        Self {
            audio_format,
            mode,
            language,
            minimum_detection_confidence,
            allow_code_switching,
        }
    }
    /// Returns the requested audio format.
    pub fn audio_format(&self) -> AudioFormat {
        self.audio_format
    }
    /// Returns the requested inference mode.
    pub fn mode(&self) -> RecognitionMode {
        self.mode
    }
    /// Returns the user's language preference.
    pub fn language(&self) -> &LanguageSelection {
        &self.language
    }
    /// Returns the minimum accepted detection confidence.
    pub fn minimum_detection_confidence(&self) -> Confidence {
        self.minimum_detection_confidence
    }
    /// Returns whether code-switching was requested.
    pub fn allow_code_switching(&self) -> bool {
        self.allow_code_switching
    }
}

/// Whether a transcript segment is provisional or final.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentFinality {
    /// Provisional text that may be revised.
    Partial,
    /// Text that the recognizer considers complete.
    Final,
}

/// A transcript segment. Text is retained exactly as returned by the model.
///
/// Optional start/end offsets are milliseconds from the beginning of one
/// recognition session's input-audio timeline. Their origin must remain stable
/// across every audio-chunk hand-off and partial/final update in that session;
/// providers must not reset offsets at chunk or utterance boundaries. Offsets
/// describe position in submitted audio, not wall-clock inference time. Omit a
/// boundary when it is unavailable rather than estimating or fabricating it.
///
/// No translation, transliteration, Unicode normalisation, rewriting, logging,
/// persistence, or network transfer is performed by this type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptSegment {
    sequence_number: u64,
    text: String,
    language: Option<LanguageTag>,
    finality: SegmentFinality,
    start_offset_ms: Option<u64>,
    end_offset_ms: Option<u64>,
}

impl TranscriptSegment {
    /// Creates a transcript segment and validates optional timing.
    pub fn try_new(
        sequence_number: u64,
        text: impl Into<String>,
        language: Option<LanguageTag>,
        finality: SegmentFinality,
        start_offset_ms: Option<u64>,
        end_offset_ms: Option<u64>,
    ) -> Result<Self, RecognitionError> {
        if let (Some(start), Some(end)) = (start_offset_ms, end_offset_ms) {
            if end < start {
                return Err(RecognitionError::InvalidSegmentTiming);
            }
        }
        Ok(Self {
            sequence_number,
            text: text.into(),
            language,
            finality,
            start_offset_ms,
            end_offset_ms,
        })
    }
    /// Returns the segment sequence number.
    pub fn sequence_number(&self) -> u64 {
        self.sequence_number
    }
    /// Returns transcript text unchanged.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Returns language metadata, when supplied.
    pub fn language(&self) -> Option<&LanguageTag> {
        self.language.as_ref()
    }
    /// Returns partial or final status.
    pub fn finality(&self) -> SegmentFinality {
        self.finality
    }
    /// Returns the optional start offset in milliseconds.
    pub fn start_offset_ms(&self) -> Option<u64> {
        self.start_offset_ms
    }
    /// Returns the optional end offset in milliseconds.
    pub fn end_offset_ms(&self) -> Option<u64> {
        self.end_offset_ms
    }
}

/// Typed, content-free recognition errors. No variant contains audio or text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecognitionError {
    /// The model capability record is empty, duplicated, or malformed.
    InvalidCapabilities,
    /// Remote-only inference is not permitted.
    RemoteRecognitionForbidden,
    /// The model does not declare the requested language.
    UnsupportedLanguage,
    /// The model does not support language identification.
    LanguageDetectionUnavailable,
    /// The model does not support the requested inference mode.
    UnsupportedMode,
    /// The model does not support the requested sample rate.
    UnsupportedSampleRate,
    /// The model does not support the requested channel count.
    UnsupportedChannelCount,
    /// The model does not support the requested PCM representation.
    UnsupportedSampleFormat,
    /// Code-switching was requested but is not declared by the model.
    CodeSwitchingUnavailable,
    /// Sample rate or channel count is zero.
    InvalidAudioFormat,
    /// No audio samples were supplied.
    EmptyAudioChunk,
    /// The borrowed sample payload exceeds the 4 MiB per-chunk limit.
    AudioChunkTooLarge,
    /// Interleaved samples do not form complete frames.
    AudioFrameAlignment,
    /// Sample slice does not match the declared PCM representation.
    SampleFormatMismatch,
    /// Audio chunk format differs from the format validated for this session.
    AudioFormatMismatch,
    /// An f32 sample is NaN or infinite.
    NonFiniteSample,
    /// Confidence exceeds the 0-10,000 basis-point range.
    InvalidConfidence,
    /// End offset precedes start offset.
    InvalidSegmentTiming,
    /// The approved model resource is missing.
    ModelResourceMissing,
    /// The model resource failed integrity or format validation.
    ModelResourceCorrupt,
    /// The local model could not be loaded.
    ModelLoadFailed,
    /// Available memory or compute resources are insufficient.
    ResourceLimitExceeded,
    /// The recognition session has already closed.
    SessionClosed,
    /// The recognition session was cancelled.
    Cancelled,
}

impl fmt::Display for RecognitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidCapabilities => "recognizer capabilities are invalid",
            Self::RemoteRecognitionForbidden => {
                "Brightdesk recognition must run locally and offline"
            }
            Self::UnsupportedLanguage => "model does not declare the requested language",
            Self::LanguageDetectionUnavailable => "model does not support language identification",
            Self::UnsupportedMode => "model does not support the requested recognition mode",
            Self::UnsupportedSampleRate => "model does not support the requested sample rate",
            Self::UnsupportedChannelCount => "model does not support the requested channel count",
            Self::UnsupportedSampleFormat => "model does not support the requested sample format",
            Self::CodeSwitchingUnavailable => "model does not declare code-switching support",
            Self::InvalidAudioFormat => "audio format requires non-zero sample rate and channels",
            Self::EmptyAudioChunk => "audio chunk contains no samples",
            Self::AudioChunkTooLarge => "audio chunk exceeds the 4 MiB payload limit",
            Self::AudioFrameAlignment => "interleaved samples do not form complete frames",
            Self::SampleFormatMismatch => "audio samples do not match the declared sample format",
            Self::AudioFormatMismatch => {
                "audio chunk format differs from the validated session format"
            }
            Self::NonFiniteSample => "floating-point audio contains a non-finite sample",
            Self::InvalidConfidence => "confidence must be between 0 and 10,000 basis points",
            Self::InvalidSegmentTiming => "transcript segment end precedes its start",
            Self::ModelResourceMissing => "approved model resource is missing",
            Self::ModelResourceCorrupt => "model resource failed integrity or format validation",
            Self::ModelLoadFailed => "local model could not be loaded",
            Self::ResourceLimitExceeded => "local model exceeded an available resource limit",
            Self::SessionClosed => "recognition session is already closed",
            Self::Cancelled => "recognition session was cancelled",
        })
    }
}

impl std::error::Error for RecognitionError {}

/// Terminal event reported by a local continuous-recognition session.
///
/// Phrase/utterance endpointing is deliberately not represented here: a
/// recognizer may emit a completed phrase and continue listening. Only a
/// provider's terminal continuous-session timeout maps to this event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecognitionSessionEvent {
    /// The recognizer has completed dictation after its own inactivity timeout.
    ///
    /// The provider must retain accepted final segments until `finish()` is
    /// called. Incomplete provisional segments must not be returned as final.
    AutomaticTimeout,
}

/// Non-fatal audio or speaking-quality findings reported by a local recognizer.
///
/// These findings help the product offer quiet, actionable guidance. They are
/// not session errors, do not end dictation, and must never be inferred solely
/// from silence or an empty transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecognitionAudioQualityIssue {
    /// Background or other speakers are interfering with speech recognition.
    BackgroundNoise,
    /// The recognizer detects no microphone signal (for example, mute or no input).
    NoMicrophoneSignal,
    /// Microphone input is clipping or otherwise too loud.
    InputTooLoud,
    /// Microphone input is below a useful recognition level.
    InputTooQuiet,
    /// The recognised speaking pace is too fast for reliable recognition.
    SpeechTooFast,
    /// The recognised speaking pace is unusually slow for the active model.
    SpeechTooSlow,
}

/// Streaming or utterance recognition session owned by a local model adapter.

/// Streaming or utterance recognition session owned by a local model adapter.
///
/// Implementations must reject chunks whose format differs from the validated
/// request, preserve native-script text, avoid all network access/persistence,
/// and release transient audio state on finish or cancel. The validated wrapper
    /// calls `cancel` automatically when an active session is dropped.
pub trait LocalRecognitionSession: Send {
    /// Sends one borrowed PCM block to the local recognizer.
    fn push_audio(
        &mut self,
        chunk: AudioChunk<'_>,
    ) -> Result<Vec<TranscriptSegment>, RecognitionError>;
    /// Polls for a terminal continuous-session event, including while no new
    /// microphone samples are available.
    ///
    /// Implementations must report `AutomaticTimeout` only when the complete
    /// dictation session has ended. A normal phrase boundary or short pause
    /// must return `None`. The default preserves compatibility for providers
    /// that do not yet expose terminal session events.
    fn poll_event(&mut self) -> Result<Option<RecognitionSessionEvent>, RecognitionError> {
        Ok(None)
    }
    /// Returns the recognizer's current, content-free audio-quality findings.
    ///
    /// The snapshot may include background noise, no microphone signal, input
    /// level, or speaking-pace findings. An empty vector clears previous hints.
    /// Implementations must not turn ordinary silence/no-match results into
    /// quality warnings, and the default keeps providers without this feature
    /// source-compatible.
    fn current_audio_quality_issues(
        &mut self,
    ) -> Result<Vec<RecognitionAudioQualityIssue>, RecognitionError> {
        Ok(Vec::new())
    }
    /// Completes the session and returns remaining final segments.
    fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError>;
    /// Cancels the session and discards transient audio; repeated calls are safe.
    /// Implementations must not panic because the validated wrapper also calls
    /// this method from `Drop`, including during unwinding from `finish`.
    fn cancel(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionState {
    Active,
    TimedOut,
    Finishing,
    Finished,
    Cancelled,
}

/// Enforces the validated request's audio format and session lifecycle around a provider.
struct ValidatedRecognitionSession {
    inner: Box<dyn LocalRecognitionSession>,
    expected_format: AudioFormat,
    state: SessionState,
}

impl LocalRecognitionSession for ValidatedRecognitionSession {
    fn push_audio(
        &mut self,
        chunk: AudioChunk<'_>,
    ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
        match self.state {
            SessionState::Active => {}
            SessionState::TimedOut | SessionState::Finishing | SessionState::Finished => {
                return Err(RecognitionError::SessionClosed)
            }
            SessionState::Cancelled => return Err(RecognitionError::Cancelled),
        }
        if chunk.format() != self.expected_format {
            return Err(RecognitionError::AudioFormatMismatch);
        }
        self.inner.push_audio(chunk)
    }

    fn poll_event(&mut self) -> Result<Option<RecognitionSessionEvent>, RecognitionError> {
        match self.state {
            SessionState::Active => {}
            SessionState::TimedOut => return Ok(None),
            SessionState::Finishing | SessionState::Finished => return Ok(None),
            SessionState::Cancelled => return Err(RecognitionError::Cancelled),
        }

        let event = self.inner.poll_event()?;
        if event == Some(RecognitionSessionEvent::AutomaticTimeout) {
            self.state = SessionState::TimedOut;
        }
        Ok(event)
    }

    fn current_audio_quality_issues(
        &mut self,
    ) -> Result<Vec<RecognitionAudioQualityIssue>, RecognitionError> {
        match self.state {
            SessionState::Active => self.inner.current_audio_quality_issues(),
            SessionState::TimedOut | SessionState::Finishing | SessionState::Finished => {
                Ok(Vec::new())
            }
            SessionState::Cancelled => Err(RecognitionError::Cancelled),
        }
    }

    fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
        match self.state {
            SessionState::Active | SessionState::TimedOut => {}
            SessionState::Finishing | SessionState::Finished => {
                return Err(RecognitionError::SessionClosed)
            }
            SessionState::Cancelled => return Err(RecognitionError::Cancelled),
        }
        // Keep the wrapper non-reusable while the provider finalises. If it
        // errors or unwinds, cancellation still releases its transient state.
        self.state = SessionState::Finishing;
        match self.inner.finish() {
            Ok(segments) => {
                self.state = SessionState::Finished;
                Ok(segments)
            }
            Err(error) => {
                self.state = SessionState::Cancelled;
                self.inner.cancel();
                Err(error)
            }
        }
    }

    fn cancel(&mut self) {
        if matches!(
            self.state,
            SessionState::Active | SessionState::TimedOut | SessionState::Finishing
        ) {
            // Change state first so repeated or re-entrant cancellation is harmless.
            self.state = SessionState::Cancelled;
            self.inner.cancel();
        }
    }
}

impl Drop for ValidatedRecognitionSession {
    fn drop(&mut self) {
        if matches!(
            self.state,
            SessionState::Active | SessionState::TimedOut | SessionState::Finishing
        ) {
            // Signal cancellation before invoking provider code so cleanup is
            // exactly once even if the provider has re-entrant drop behavior.
            self.state = SessionState::Cancelled;
            self.inner.cancel();
        }
    }
}

// Provider implementations are internal to Brightdesk-Voice. Product crates
// consume the public safe LocalRecognizer interface and cannot call the raw
// session factory or accidentally skip request validation.
mod recognizer_backend {
    use super::{
        LocalRecognitionSession, RecognitionError, RecognitionRequest, RecognizerCapabilities,
    };

    pub trait RecognizerBackend: Send + Sync {
        fn capabilities(&self) -> &RecognizerCapabilities;

        fn create_session(
            &self,
            request: RecognitionRequest,
        ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError>;
    }
}

/// Provider-neutral interface for an approved offline recognizer.
///
/// The backend hook is private to this crate. Product code receives only the
/// safe session-start method, which validates capabilities before audio can
/// reach a provider. Recognizers must never use cloud inference or network I/O.
#[allow(private_bounds)]
pub trait LocalRecognizer: recognizer_backend::RecognizerBackend {
    /// Returns the immutable model capability record.
    fn capabilities(&self) -> &RecognizerCapabilities {
        recognizer_backend::RecognizerBackend::capabilities(self)
    }

    /// Validates the request and starts a provider session.
    fn start_session(
        &self,
        request: RecognitionRequest,
    ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
        LocalRecognizer::capabilities(self).validate_request(&request)?;
        let expected_format = request.audio_format();
        let inner = recognizer_backend::RecognizerBackend::create_session(self, request)?;
        Ok(Box::new(ValidatedRecognitionSession {
            inner,
            expected_format,
            state: SessionState::Active,
        }))
    }
}

#[allow(private_bounds)]
impl<T: recognizer_backend::RecognizerBackend + ?Sized> LocalRecognizer for T {}

/// Test-only support for exercising the recognizer pipeline without model weights.
///
/// Enable the crate's `test-support` feature to expose this module. The no-op
/// recognizer consumes only frame counts, stores no audio samples, and always
/// emits an empty transcript. Supply an explicit capability record so tests
/// cannot accidentally mistake this helper for a real speech model.
#[cfg(feature = "test-support")]
pub mod testing {
    use super::{
        AudioChunk, LocalRecognitionSession, RecognitionAudioQualityIssue, RecognitionError,
        RecognitionRequest, RecognitionSessionEvent, RecognizerCapabilities, TranscriptSegment,
    };
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    #[derive(Default)]
    struct Counters {
        sessions_started: AtomicU64,
        chunks_received: AtomicU64,
        frames_received: AtomicU64,
        sessions_finished: AtomicU64,
        sessions_cancelled: AtomicU64,
    }

    /// Content-free statistics emitted by the no-op test recognizer.
    ///
    /// This snapshot deliberately contains counts only. It cannot expose
    /// sample data, transcript text, or a reference to caller-owned buffers.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct NoopStatsSnapshot {
        sessions_started: u64,
        chunks_received: u64,
        frames_received: u64,
        sessions_finished: u64,
        sessions_cancelled: u64,
    }

    impl NoopStatsSnapshot {
        /// Number of sessions successfully created after request validation.
        pub const fn sessions_started(self) -> u64 {
            self.sessions_started
        }

        /// Number of audio chunks accepted by the no-op session.
        pub const fn chunks_received(self) -> u64 {
            self.chunks_received
        }

        /// Number of complete interleaved frames counted across accepted chunks.
        pub const fn frames_received(self) -> u64 {
            self.frames_received
        }

        /// Number of sessions successfully finished.
        pub const fn sessions_finished(self) -> u64 {
            self.sessions_finished
        }

        /// Number of sessions cancelled.
        pub const fn sessions_cancelled(self) -> u64 {
            self.sessions_cancelled
        }
    }

    /// A local test recognizer that consumes audio without recognising speech.
    ///
    /// It is available only with the `test-support` Cargo feature. It accepts
    /// the capability record supplied by the caller, so tests remain explicit
    /// about the language/mode/format combinations being validated.
    pub struct NoopRecognizer {
        capabilities: RecognizerCapabilities,
        counters: Arc<Counters>,
    }

    impl NoopRecognizer {
        /// Creates a no-op recognizer with an explicit synthetic capability set.
        pub fn new(capabilities: RecognizerCapabilities) -> Self {
            Self {
                capabilities,
                counters: Arc::new(Counters::default()),
            }
        }

        /// Returns a content-free snapshot of pipeline activity.
        pub fn stats(&self) -> NoopStatsSnapshot {
            NoopStatsSnapshot {
                sessions_started: self.counters.sessions_started.load(Ordering::Relaxed),
                chunks_received: self.counters.chunks_received.load(Ordering::Relaxed),
                frames_received: self.counters.frames_received.load(Ordering::Relaxed),
                sessions_finished: self.counters.sessions_finished.load(Ordering::Relaxed),
                sessions_cancelled: self.counters.sessions_cancelled.load(Ordering::Relaxed),
            }
        }
    }

    struct NoopSession {
        counters: Arc<Counters>,
    }

    impl LocalRecognitionSession for NoopSession {
        fn push_audio(
            &mut self,
            chunk: AudioChunk<'_>,
        ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            self.counters
                .chunks_received
                .fetch_add(1, Ordering::Relaxed);
            let frames = u64::try_from(chunk.frame_count()).unwrap_or(u64::MAX);
            self.counters
                .frames_received
                .fetch_add(frames, Ordering::Relaxed);

            // Do not inspect, clone, store, or retain the borrowed sample slice.
            Ok(Vec::new())
        }

        fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            self.counters
                .sessions_finished
                .fetch_add(1, Ordering::Relaxed);
            Ok(Vec::new())
        }

        fn cancel(&mut self) {
            self.counters
                .sessions_cancelled
                .fetch_add(1, Ordering::Relaxed);
        }
    }

    impl super::recognizer_backend::RecognizerBackend for NoopRecognizer {
        fn capabilities(&self) -> &RecognizerCapabilities {
            &self.capabilities
        }

        fn create_session(
            &self,
            _request: RecognitionRequest,
        ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
            self.counters
                .sessions_started
                .fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(NoopSession {
                counters: Arc::clone(&self.counters),
            }))
        }
    }

    /// A test-only local recognizer that returns caller-supplied transcript
    /// segments. It never inspects or retains PCM samples.
    ///
    /// Use this to verify that audio-pipeline layers preserve native-script
    /// partial and final text exactly as a provider supplies it.
    pub struct ScriptedRecognizer {
        capabilities: RecognizerCapabilities,
        push_segments: Vec<TranscriptSegment>,
        finish_segments: Vec<TranscriptSegment>,
        automatic_timeout: bool,
        audio_quality_issues: Vec<RecognitionAudioQualityIssue>,
        audio_quality_snapshots: Vec<Vec<RecognitionAudioQualityIssue>>,
    }

    impl ScriptedRecognizer {
        /// Creates a scripted recognizer with explicit local capabilities and
        /// transcript segments to return from audio pushes and session finish.
        pub fn new(
            capabilities: RecognizerCapabilities,
            push_segments: Vec<TranscriptSegment>,
            finish_segments: Vec<TranscriptSegment>,
        ) -> Self {
            Self {
                capabilities,
                push_segments,
                finish_segments,
                automatic_timeout: false,
                audio_quality_issues: Vec::new(),
                audio_quality_snapshots: Vec::new(),
            }
        }

        /// Creates a scripted recognizer that emits one terminal automatic
        /// timeout event on its first poll.
        pub fn new_with_automatic_timeout(
            capabilities: RecognizerCapabilities,
            push_segments: Vec<TranscriptSegment>,
            finish_segments: Vec<TranscriptSegment>,
        ) -> Self {
            Self {
                capabilities,
                push_segments,
                finish_segments,
                automatic_timeout: true,
                audio_quality_issues: Vec::new(),
                audio_quality_snapshots: Vec::new(),
            }
        }
        /// Creates a scripted recognizer that reports current content-free
        /// audio-quality findings while keeping the dictation session active.
        pub fn new_with_audio_quality_issues(
            capabilities: RecognizerCapabilities,
            push_segments: Vec<TranscriptSegment>,
            finish_segments: Vec<TranscriptSegment>,
            audio_quality_issues: Vec<RecognitionAudioQualityIssue>,
        ) -> Self {
            Self {
                capabilities,
                push_segments,
                finish_segments,
                automatic_timeout: false,
                audio_quality_issues,
                audio_quality_snapshots: Vec::new(),
            }
        }

        /// Creates a scripted recognizer whose quality findings change on each poll.
        ///
        /// Each supplied vector is a complete current-state snapshot. An empty
        /// snapshot clears prior findings. After the final snapshot, the last
        /// snapshot remains active for subsequent polls.
        pub fn new_with_audio_quality_snapshots(
            capabilities: RecognizerCapabilities,
            push_segments: Vec<TranscriptSegment>,
            finish_segments: Vec<TranscriptSegment>,
            audio_quality_snapshots: Vec<Vec<RecognitionAudioQualityIssue>>,
        ) -> Self {
            Self {
                capabilities,
                push_segments,
                finish_segments,
                automatic_timeout: false,
                audio_quality_issues: Vec::new(),
                audio_quality_snapshots,
            }
        }
    }

    struct ScriptedSession {
        push_segments: Vec<TranscriptSegment>,
        finish_segments: Vec<TranscriptSegment>,
        automatic_timeout_pending: bool,
        audio_quality_issues: Vec<RecognitionAudioQualityIssue>,
        audio_quality_snapshots: VecDeque<Vec<RecognitionAudioQualityIssue>>,
    }

    impl LocalRecognitionSession for ScriptedSession {
        fn push_audio(
            &mut self,
            _chunk: AudioChunk<'_>,
        ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Ok(self.push_segments.clone())
        }

        fn poll_event(
            &mut self,
        ) -> Result<Option<RecognitionSessionEvent>, RecognitionError> {
            if self.automatic_timeout_pending {
                self.automatic_timeout_pending = false;
                Ok(Some(RecognitionSessionEvent::AutomaticTimeout))
            } else {
                Ok(None)
            }
        }

        fn current_audio_quality_issues(
            &mut self,
        ) -> Result<Vec<RecognitionAudioQualityIssue>, RecognitionError> {
            if let Some(snapshot) = self.audio_quality_snapshots.pop_front() {
                self.audio_quality_issues = snapshot;
            }
            Ok(self.audio_quality_issues.clone())
        }

        fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Ok(std::mem::take(&mut self.finish_segments))
        }

        fn cancel(&mut self) {
            self.push_segments.clear();
            self.finish_segments.clear();
        }
    }

    impl super::recognizer_backend::RecognizerBackend for ScriptedRecognizer {
        fn capabilities(&self) -> &RecognizerCapabilities {
            &self.capabilities
        }

        fn create_session(
            &self,
            _request: RecognitionRequest,
        ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
            Ok(Box::new(ScriptedSession {
                push_segments: self.push_segments.clone(),
                finish_segments: self.finish_segments.clone(),
                automatic_timeout_pending: self.automatic_timeout,
                audio_quality_issues: self.audio_quality_issues.clone(),
                audio_quality_snapshots: self.audio_quality_snapshots.clone().into(),
            }))
        }
    }
}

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
            vec![PcmSampleFormat::F32],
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
        let detected =
            LanguageDetection::new(tag("en"), Confidence::from_basis_points(9_900).unwrap());

        let resolution = capabilities().resolve_language(
            &LanguageSelection::Selected(selected.clone()),
            Some(&detected),
            Confidence::from_basis_points(7_500).unwrap(),
        );

        assert_eq!(resolution, LanguageResolution::UserSelected(selected));
    }

    #[test]
    fn automatic_detection_below_threshold_requires_user_selection() {
        let detected =
            LanguageDetection::new(tag("en"), Confidence::from_basis_points(6_000).unwrap());

        let resolution = capabilities().resolve_language(
            &LanguageSelection::Automatic,
            Some(&detected),
            Confidence::from_basis_points(8_000).unwrap(),
        );

        assert_eq!(resolution, LanguageResolution::NeedsUserSelection);
    }

    #[test]
    fn automatic_detection_accepts_only_supported_languages_above_threshold() {
        let detected =
            LanguageDetection::new(tag("kmr"), Confidence::from_basis_points(9_100).unwrap());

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
        )
        .unwrap();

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
    #[test]
    fn rejects_remote_only_model_execution() {
        assert_eq!(
            RecognizerCapabilities::new(
                "remote-model",
                "1.0",
                vec![tag("en")],
                vec![RecognitionMode::Utterance],
                vec![PcmSampleFormat::F32],
                vec![16_000],
                vec![1],
                false,
                false,
                false,
            ),
            Err(RecognitionError::RemoteRecognitionForbidden)
        );
    }

    #[test]
    fn rejects_zero_sample_rate_and_zero_channel_count() {
        assert_eq!(
            AudioFormat::new(0, 1, PcmSampleFormat::F32),
            Err(RecognitionError::InvalidAudioFormat)
        );
        assert_eq!(
            AudioFormat::new(16_000, 0, PcmSampleFormat::F32),
            Err(RecognitionError::InvalidAudioFormat)
        );
    }

    #[test]
    fn automatic_detection_does_not_accept_a_language_outside_model_capabilities() {
        let detected =
            LanguageDetection::new(tag("ar"), Confidence::from_basis_points(9_900).unwrap());
        assert_eq!(
            capabilities().resolve_language(
                &LanguageSelection::Automatic,
                Some(&detected),
                Confidence::from_basis_points(8_000).unwrap(),
            ),
            LanguageResolution::NeedsUserSelection
        );
    }

    #[test]
    fn request_language_resolution_uses_its_configured_confidence_threshold() {
        let request = RecognitionRequest::new(
            AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
            RecognitionMode::Utterance,
            LanguageSelection::Automatic,
            Confidence::from_basis_points(9_000).unwrap(),
            false,
        );
        let detected =
            LanguageDetection::new(tag("en"), Confidence::from_basis_points(8_500).unwrap());

        assert_eq!(
            capabilities().resolve_request_language(&request, Some(&detected)),
            LanguageResolution::NeedsUserSelection
        );
    }

    #[test]
    fn parses_extensions_and_private_use_without_changing_language_identity() {
        assert_eq!(tag("EN-us-u-ca-gregory").as_str(), "en-US-u-ca-gregory");
        assert_eq!(tag("KMR-x-Local").as_str(), "kmr-x-local");
    }

    #[test]
    fn local_recognizer_validates_requests_before_calling_its_provider_factory() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct FakeRecognizer {
            capabilities: RecognizerCapabilities,
            start_calls: AtomicUsize,
        }

        impl super::recognizer_backend::RecognizerBackend for FakeRecognizer {
            fn capabilities(&self) -> &RecognizerCapabilities {
                &self.capabilities
            }

            fn create_session(
                &self,
                _request: RecognitionRequest,
            ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
                self.start_calls.fetch_add(1, Ordering::SeqCst);
                Err(RecognitionError::ModelLoadFailed)
            }
        }

        let fake = FakeRecognizer {
            capabilities: capabilities(),
            start_calls: AtomicUsize::new(0),
        };

        let result = fake.start_session(request(LanguageSelection::Selected(tag("ar"))));

        assert!(matches!(result, Err(RecognitionError::UnsupportedLanguage)));
        assert_eq!(fake.start_calls.load(Ordering::SeqCst), 0);
    }

    struct CountingSession {
        cancel_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl LocalRecognitionSession for CountingSession {
        fn push_audio(
            &mut self,
            _chunk: AudioChunk<'_>,
        ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Ok(Vec::new())
        }

        fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Ok(Vec::new())
        }

        fn cancel(&mut self) {
            self.cancel_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    struct CountingRecognizer {
        capabilities: RecognizerCapabilities,
        factory_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        cancel_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl super::recognizer_backend::RecognizerBackend for CountingRecognizer {
        fn capabilities(&self) -> &RecognizerCapabilities {
            &self.capabilities
        }

        fn create_session(
            &self,
            _request: RecognitionRequest,
        ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
            self.factory_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(Box::new(CountingSession {
                cancel_calls: self.cancel_calls.clone(),
            }))
        }
    }

    struct FailingFinishSession {
        cancel_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl LocalRecognitionSession for FailingFinishSession {
        fn push_audio(
            &mut self,
            _chunk: AudioChunk<'_>,
        ) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Ok(Vec::new())
        }

        fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionError> {
            Err(RecognitionError::ModelLoadFailed)
        }

        fn cancel(&mut self) {
            self.cancel_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    struct FailingFinishRecognizer {
        capabilities: RecognizerCapabilities,
        cancel_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl super::recognizer_backend::RecognizerBackend for FailingFinishRecognizer {
        fn capabilities(&self) -> &RecognizerCapabilities {
            &self.capabilities
        }

        fn create_session(
            &self,
            _request: RecognitionRequest,
        ) -> Result<Box<dyn LocalRecognitionSession>, RecognitionError> {
            Ok(Box::new(FailingFinishSession {
                cancel_calls: self.cancel_calls.clone(),
            }))
        }
    }

    fn counting_recognizer() -> CountingRecognizer {
        CountingRecognizer {
            capabilities: capabilities(),
            factory_calls: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            cancel_calls: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    #[test]
    fn validated_session_rejects_audio_format_changes_after_session_start() {
        let recognizer = counting_recognizer();
        let mut session = recognizer
            .start_session(request(LanguageSelection::Selected(tag("en"))))
            .unwrap();

        let changed_format = AudioFormat::new(48_000, 1, PcmSampleFormat::F32).unwrap();
        let changed_chunk = AudioChunk::new(changed_format, PcmSamples::F32(&[0.1, 0.2])).unwrap();

        assert_eq!(
            session.push_audio(changed_chunk),
            Err(RecognitionError::AudioFormatMismatch)
        );
        assert_eq!(
            recognizer
                .factory_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn validated_session_rejects_audio_and_finish_after_successful_finish() {
        let recognizer = counting_recognizer();
        let mut session = recognizer
            .start_session(request(LanguageSelection::Selected(tag("en"))))
            .unwrap();
        session.finish().unwrap();

        let format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
        let chunk = AudioChunk::new(format, PcmSamples::F32(&[0.1])).unwrap();

        assert_eq!(
            session.push_audio(chunk),
            Err(RecognitionError::SessionClosed)
        );
        assert_eq!(session.finish(), Err(RecognitionError::SessionClosed));
    }

    #[test]
    fn validated_session_makes_cancellation_idempotent_and_rejects_later_audio() {
        let recognizer = counting_recognizer();
        let mut session = recognizer
            .start_session(request(LanguageSelection::Selected(tag("en"))))
            .unwrap();
        session.cancel();
        session.cancel();

        let format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
        let chunk = AudioChunk::new(format, PcmSamples::F32(&[0.1])).unwrap();

        assert_eq!(session.push_audio(chunk), Err(RecognitionError::Cancelled));
        assert_eq!(session.finish(), Err(RecognitionError::Cancelled));
        assert_eq!(
            recognizer
                .cancel_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn audio_chunks_accept_the_exact_four_mebibyte_payload_limit() {
        let format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
        let samples = vec![0.0_f32; MAX_AUDIO_CHUNK_BYTES / std::mem::size_of::<f32>()];
        let chunk = AudioChunk::new(format, PcmSamples::F32(&samples)).unwrap();

        assert_eq!(chunk.frame_count(), samples.len());
    }

    #[test]
    fn audio_chunks_reject_payloads_above_four_mebibytes() {
        let format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
        let samples = vec![0.0_f32; MAX_AUDIO_CHUNK_BYTES / std::mem::size_of::<f32>() + 1];

        assert_eq!(
            AudioChunk::new(format, PcmSamples::F32(&samples)),
            Err(RecognitionError::AudioChunkTooLarge)
        );
    }

    #[test]
    fn audio_chunk_limit_uses_the_actual_sample_representation_size() {
        let format = AudioFormat::new(16_000, 1, PcmSampleFormat::I16).unwrap();
        let samples = vec![0_i16; MAX_AUDIO_CHUNK_BYTES / std::mem::size_of::<i16>() + 1];

        assert_eq!(
            AudioChunk::new(format, PcmSamples::I16(&samples)),
            Err(RecognitionError::AudioChunkTooLarge)
        );
    }

    #[test]
    fn dropping_an_active_validated_session_cancels_the_provider_once() {
        let recognizer = counting_recognizer();
        let session = recognizer
            .start_session(request(LanguageSelection::Selected(tag("en"))))
            .unwrap();

        drop(session);

        assert_eq!(
            recognizer
                .cancel_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[test]
    fn dropping_a_finished_validated_session_does_not_cancel_the_provider() {
        let recognizer = counting_recognizer();
        let mut session = recognizer
            .start_session(request(LanguageSelection::Selected(tag("en"))))
            .unwrap();

        session.finish().unwrap();
        drop(session);

        assert_eq!(
            recognizer
                .cancel_calls
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[test]
    fn validated_session_cancels_provider_when_finish_fails() {
        let cancel_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let recognizer = FailingFinishRecognizer {
            capabilities: capabilities(),
            cancel_calls: cancel_calls.clone(),
        };
        let mut session = recognizer
            .start_session(request(LanguageSelection::Selected(tag("en"))))
            .unwrap();

        assert_eq!(session.finish(), Err(RecognitionError::ModelLoadFailed));
        drop(session);

        assert_eq!(cancel_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
