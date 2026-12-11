use brightdesk_voice_core::commands::{
    parse_spoken_command, SpokenCommand, SpokenCommandMode, SpokenCommandOutcome,
};
use brightdesk_voice_core::{Confidence, LanguageTag};

fn language(value: &str) -> LanguageTag {
    LanguageTag::parse(value).unwrap()
}

fn confidence(value: u16) -> Confidence {
    Confidence::from_basis_points(value).unwrap()
}

#[test]
fn dictation_mode_is_the_default_and_never_executes_command_like_words() {
    let mode = SpokenCommandMode::default();
    let result = parse_spoken_command(
        "comma",
        &language("en-AU"),
        mode,
        Some(confidence(9_900)),
        Some(confidence(8_000)),
    );

    assert_eq!(mode, SpokenCommandMode::Dictation);
    assert_eq!(result, SpokenCommandOutcome::Literal("comma"));
}

#[test]
fn explicit_command_mode_returns_a_typed_punctuation_intent() {
    let result = parse_spoken_command(
        "  Full Stop  ",
        &language("en-AU"),
        SpokenCommandMode::Commands,
        Some(confidence(9_500)),
        Some(confidence(8_000)),
    );

    assert_eq!(
        result,
        SpokenCommandOutcome::Intent(SpokenCommand::FullStop)
    );
}

#[test]
fn punctuation_aliases_are_exact_and_case_insensitive() {
    for (phrase, expected) in [
        ("comma", SpokenCommand::Comma),
        ("insert comma", SpokenCommand::Comma),
        ("period", SpokenCommand::FullStop),
        ("question mark", SpokenCommand::QuestionMark),
        ("exclamation mark", SpokenCommand::ExclamationMark),
        ("colon", SpokenCommand::Colon),
        ("semicolon", SpokenCommand::Semicolon),
        ("new line", SpokenCommand::NewLine),
        ("new paragraph", SpokenCommand::NewParagraph),
        ("stop dictation", SpokenCommand::StopDictation),
    ] {
        assert_eq!(
            parse_spoken_command(
                phrase,
                &language("en-AU"),
                SpokenCommandMode::Commands,
                Some(confidence(9_500)),
                Some(confidence(8_000)),
            ),
            SpokenCommandOutcome::Intent(expected),
            "unexpected result for {phrase}"
        );
    }
}

#[test]
fn absent_or_uncalibrated_confidence_falls_back_to_literal_text() {
    for (score, threshold) in [
        (None, Some(confidence(8_000))),
        (Some(confidence(7_999)), Some(confidence(8_000))),
        (Some(confidence(9_500)), None),
        (Some(confidence(9_500)), Some(Confidence::ZERO)),
    ] {
        assert_eq!(
            parse_spoken_command(
                "comma",
                &language("en-AU"),
                SpokenCommandMode::Commands,
                score,
                threshold,
            ),
            SpokenCommandOutcome::Literal("comma")
        );
    }
}

#[test]
fn unsupported_locales_fall_back_to_literal_text() {
    assert_eq!(
        parse_spoken_command(
            "comma",
            &language("en-US"),
            SpokenCommandMode::Commands,
            Some(confidence(9_900)),
            Some(confidence(8_000)),
        ),
        SpokenCommandOutcome::Literal("comma")
    );
}

#[test]
fn a_sentence_containing_a_command_word_is_never_treated_as_a_command() {
    let sentence = "Please add a comma before the next phrase.";

    assert_eq!(
        parse_spoken_command(
            sentence,
            &language("en-AU"),
            SpokenCommandMode::Commands,
            Some(confidence(9_900)),
            Some(confidence(8_000)),
        ),
        SpokenCommandOutcome::Literal(sentence)
    );
}

#[test]
fn unrecognised_and_empty_phrases_are_preserved_verbatim() {
    for phrase in ["", "delete the whole document", "new paragraph please"] {
        assert_eq!(
            parse_spoken_command(
                phrase,
                &language("en-AU"),
                SpokenCommandMode::Commands,
                Some(confidence(9_900)),
                Some(confidence(8_000)),
            ),
            SpokenCommandOutcome::Literal(phrase)
        );
    }
}
