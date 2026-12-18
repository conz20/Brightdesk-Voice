//! Deterministic, provider-neutral spoken-command proposals.
//!
//! Literal dictation is always the default. This prototype accepts only a
//! small exact English (Australia) phrase list when the product explicitly
//! enables command mode and supplies a positive, model-evaluated confidence
//! threshold. It proposes typed intents only; it never edits product content.

use super::{Confidence, LanguageTag};

/// Whether an explicitly started dictation session is in literal or command mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpokenCommandMode {
    /// Preserve every recognised phrase as literal text.
    #[default]
    Dictation,
    /// Evaluate exact allow-listed phrases as typed command proposals.
    Commands,
}

/// The initial, deliberately small set of supported command intents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpokenCommand {
    /// Insert the locale's comma character.
    Comma,
    /// Insert the locale's sentence-ending punctuation.
    FullStop,
    /// Insert the locale's question mark.
    QuestionMark,
    /// Insert the locale's exclamation mark.
    ExclamationMark,
    /// Insert the locale's colon.
    Colon,
    /// Insert the locale's semicolon.
    Semicolon,
    /// Insert a line break.
    NewLine,
    /// Insert a paragraph boundary.
    NewParagraph,
    /// Request the normal dictation stop lifecycle.
    StopDictation,
}

/// Result of examining one recognised phrase.
///
/// A literal result borrows the original text unchanged. An intent is only a
/// proposal: the owning product must independently validate its active target
/// and capability before carrying out any effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpokenCommandOutcome<'a> {
    /// Insert or preview the recognised words as ordinary text.
    Literal(&'a str),
    /// A typed allow-listed intent for a product-owned adapter to validate.
    Intent(SpokenCommand),
}

/// Parses one phrase without interpreting arbitrary natural language.
///
/// This initial grammar is experimental and limited to `en-AU`. The caller
/// must provide both a recognised confidence and a positive threshold that
/// has been measured for the exact model/locale pair. Missing or zero threshold,
/// missing confidence, unsupported locales, ambiguous/non-exact phrases, and
/// command mode being off all fall back to the original literal text.
///
/// No default threshold is supplied here: a model without calibrated confidence
/// cannot enable spoken commands through this function.
pub fn parse_spoken_command<'a>(
    utterance: &'a str,
    language: &LanguageTag,
    mode: SpokenCommandMode,
    recognition_confidence: Option<Confidence>,
    minimum_confidence: Option<Confidence>,
) -> SpokenCommandOutcome<'a> {
    if mode != SpokenCommandMode::Commands || language.as_str() != "en-AU" {
        return SpokenCommandOutcome::Literal(utterance);
    }

    let (Some(confidence), Some(minimum)) = (recognition_confidence, minimum_confidence) else {
        return SpokenCommandOutcome::Literal(utterance);
    };
    if minimum == Confidence::ZERO || confidence < minimum {
        return SpokenCommandOutcome::Literal(utterance);
    }

    let phrase = utterance.trim().to_ascii_lowercase();
    let command = match phrase.as_str() {
        "comma" | "insert comma" => SpokenCommand::Comma,
        "full stop" | "period" => SpokenCommand::FullStop,
        "question mark" => SpokenCommand::QuestionMark,
        "exclamation mark" => SpokenCommand::ExclamationMark,
        "colon" => SpokenCommand::Colon,
        "semicolon" => SpokenCommand::Semicolon,
        "new line" => SpokenCommand::NewLine,
        "new paragraph" => SpokenCommand::NewParagraph,
        "stop dictation" => SpokenCommand::StopDictation,
        _ => return SpokenCommandOutcome::Literal(utterance),
    };

    SpokenCommandOutcome::Intent(command)
}
