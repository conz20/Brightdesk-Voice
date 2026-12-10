use brightdesk_voice_core::language_preferences::{
    LanguageMatch, LanguagePreferenceSource, LanguagePreferences,
};
use brightdesk_voice_core::LanguageTag;

fn tag(value: &str) -> LanguageTag {
    LanguageTag::parse(value).expect("test tag should be valid")
}

#[test]
fn ordered_system_preferences_preserve_order_and_discard_invalid_and_duplicates() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::MacOs,
        ["en-AU", "fr-FR", "EN-au", "not_a_tag", "ja-JP"],
    );

    let tags: Vec<&str> = preferences
        .entries()
        .iter()
        .map(|entry| entry.tag().as_str())
        .collect();

    assert_eq!(tags, ["en-AU", "fr-FR", "ja-JP"]);
}

#[test]
fn linux_language_priority_list_precedes_locale_and_keeps_locale_as_fallback() {
    let preferences = LanguagePreferences::from_linux_environment(
        Some("fr:de_DE"),
        Some("en_AU.UTF-8"),
        Some("es_ES.UTF-8"),
        Some("en_GB.UTF-8"),
    );

    let tags: Vec<&str> = preferences
        .entries()
        .iter()
        .map(|entry| entry.tag().as_str())
        .collect();

    assert_eq!(tags, ["fr", "de-DE", "en-AU"]);
    assert_eq!(
        preferences.entries()[0].source(),
        LanguagePreferenceSource::LinuxLanguageList
    );
    assert_eq!(
        preferences.entries()[2].source(),
        LanguagePreferenceSource::LinuxLcAll
    );
}

#[test]
fn linux_lc_all_c_locale_disables_language_priority_list() {
    let preferences = LanguagePreferences::from_linux_environment(
        Some("fr:de"),
        Some("C.UTF-8"),
        Some("es_ES.UTF-8"),
        Some("en_GB.UTF-8"),
    );

    assert!(preferences.is_empty());
}

#[test]
fn linux_locale_parser_handles_codesets_and_known_script_modifiers() {
    let preferences = LanguagePreferences::from_linux_environment(
        None,
        None,
        Some("sr_RS.UTF-8@latin"),
        None,
    );

    assert_eq!(preferences.entries().len(), 1);
    assert_eq!(preferences.entries()[0].tag().as_str(), "sr-Latn-RS");
}

#[test]
fn electron_adapter_preferences_preserve_native_operating_system_order() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Electron,
        ["fr-CA", "en-US", "zh-Hans-CN"],
    );

    assert_eq!(preferences.entries()[0].tag().as_str(), "fr-CA");
    assert_eq!(preferences.entries()[1].tag().as_str(), "en-US");
    assert_eq!(
        preferences.entries()[0].source(),
        LanguagePreferenceSource::Electron
    );
}

#[test]
fn exact_match_is_selected_before_any_region_fallback() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Windows,
        ["en-AU", "fr-FR"],
    );

    let result = preferences.match_supported_languages(&[tag("en"), tag("fr-FR")]);

    assert_eq!(
        result,
        LanguageMatch::Exact {
            requested: tag("fr-FR"),
            supported: tag("fr-FR"),
            preference_index: 1,
        }
    );
}

#[test]
fn locale_specific_preference_can_fall_back_to_a_generic_same_language_model() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Windows,
        ["en-AU"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("en")]),
        LanguageMatch::GenericLanguageFallback {
            requested: tag("en-AU"),
            supported: tag("en"),
            preference_index: 0,
        }
    );
}

#[test]
fn different_regional_model_requires_user_choice_instead_of_silent_substitution() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Windows,
        ["en-AU"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("en-GB")]),
        LanguageMatch::NeedsUserChoice {
            requested: tag("en-AU"),
            candidates: vec![tag("en-GB")],
            preference_index: 0,
        }
    );
}

#[test]
fn script_mismatch_is_never_used_as_an_automatic_fallback() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Windows,
        ["zh-Hant-TW"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("zh-Hans")]),
        LanguageMatch::NoCompatibleModel
    );
}

#[test]
fn language_families_are_not_collapsed_to_macrolanguages() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Windows,
        ["kmr"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("ku")]),
        LanguageMatch::NoCompatibleModel
    );
}

#[test]
fn extlang_identity_is_not_collapsed_to_its_primary_language() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Electron,
        ["zh-cmn-Hans-CN"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("zh-Hans")]),
        LanguageMatch::NoCompatibleModel
    );
}

#[test]
fn extlang_is_compared_as_part_of_a_specific_language_identity() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Electron,
        ["zh-cmn-Hans-CN"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("zh-cmn-Hans")]),
        LanguageMatch::GenericLanguageFallback {
            requested: tag("zh-cmn-Hans-CN"),
            supported: tag("zh-cmn-Hans"),
            preference_index: 0,
        }
    );
}

#[test]
fn locale_with_a_variant_is_not_silently_reduced_to_a_generic_language() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Electron,
        ["sl-rozaj"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("sl")]),
        LanguageMatch::NeedsUserChoice {
            requested: tag("sl-rozaj"),
            candidates: vec![tag("sl")],
            preference_index: 0,
        }
    );
}

#[test]
fn locale_with_a_unicode_extension_is_not_silently_reduced_to_a_generic_language() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::Electron,
        ["en-AU-u-ca-gregory"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("en")]),
        LanguageMatch::NeedsUserChoice {
            requested: tag("en-AU-u-ca-gregory"),
            candidates: vec![tag("en")],
            preference_index: 0,
        }
    );
}

#[test]
fn generic_locale_with_multiple_regional_models_requires_user_choice() {
    let preferences = LanguagePreferences::from_ordered_tags(
        LanguagePreferenceSource::MacOs,
        ["en"],
    );

    assert_eq!(
        preferences.match_supported_languages(&[tag("en-AU"), tag("en-GB")]),
        LanguageMatch::NeedsUserChoice {
            requested: tag("en"),
            candidates: vec![tag("en-AU"), tag("en-GB")],
            preference_index: 0,
        }
    );
}
