use brightdesk_voice_core::language_preferences::{LanguagePreferenceSource, LanguagePreferences};
use brightdesk_voice_core::model_pack_selection::{
    select_language_pack, DesktopPlatform, DeviceResources, ModelPackApproval, ModelPackCandidate,
    ModelPackSelection,
};
use brightdesk_voice_core::{LanguageTag, RecognitionMode};

fn tag(value: &str) -> LanguageTag {
    LanguageTag::parse(value).expect("test tag should be valid")
}

fn preferences(values: &[&str]) -> LanguagePreferences {
    LanguagePreferences::from_ordered_tags(LanguagePreferenceSource::Electron, values)
}

#[allow(clippy::too_many_arguments)]
fn candidate(
    pack_id: &str,
    languages: &[&str],
    approval: ModelPackApproval,
    installed: bool,
    platforms: &[DesktopPlatform],
    modes: &[RecognitionMode],
    download_size_bytes: u64,
    minimum_ram_bytes: Option<u64>,
) -> ModelPackCandidate {
    ModelPackCandidate {
        pack_id: pack_id.to_owned(),
        pack_version: "1.0.0".to_owned(),
        approval,
        installed,
        approved_languages: languages.iter().map(|value| tag(value)).collect(),
        supported_platforms: platforms.to_vec(),
        supported_modes: modes.to_vec(),
        download_size_bytes,
        minimum_ram_bytes,
    }
}

fn device(free_disk: u64, memory: Option<u64>) -> DeviceResources {
    DeviceResources {
        platform: DesktopPlatform::MacOsArm64,
        free_storage_bytes: free_disk,
        available_memory_bytes: memory,
    }
}

const APPROVED: ModelPackApproval = ModelPackApproval::ApprovedForLocalDelivery;
const RESEARCH: ModelPackApproval = ModelPackApproval::ResearchCandidate;
const BLOCKED: ModelPackApproval = ModelPackApproval::BlockedPendingRightsReview;
const MAC: &[DesktopPlatform] = &[DesktopPlatform::MacOsArm64];
const STREAMING: &[RecognitionMode] = &[RecognitionMode::Streaming];
const UTTERANCE: &[RecognitionMode] = &[RecognitionMode::Utterance];

#[test]
fn selects_the_only_approved_exact_pack_when_platform_and_resources_fit() {
    let packs = [candidate(
        "en-au-streaming",
        &["en-AU"],
        APPROVED,
        false,
        MAC,
        STREAMING,
        400,
        Some(800),
    )];

    let result = select_language_pack(
        &preferences(&["en-AU"]),
        &packs,
        &device(500, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert_eq!(
        result,
        ModelPackSelection::Selected {
            pack_id: "en-au-streaming".to_owned(),
            pack_version: "1.0.0".to_owned(),
            requested_language: tag("en-AU"),
            matched_language: tag("en-AU"),
            already_installed: false,
            download_size_bytes: 400,
            recognition_mode: RecognitionMode::Streaming,
        }
    );
}

#[test]
fn exact_language_pack_wins_over_a_generic_language_fallback() {
    let packs = [
        candidate(
            "en-generic",
            &["en"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
        candidate(
            "en-au-exact",
            &["en-AU"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            500,
            None,
        ),
    ];

    let result = select_language_pack(
        &preferences(&["en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(
        matches!(result, ModelPackSelection::Selected { pack_id, .. } if pack_id == "en-au-exact")
    );
}

#[test]
fn treats_different_versions_of_one_pack_as_distinct_choices() {
    let first = candidate(
        "en-au",
        &["en-AU"],
        APPROVED,
        true,
        MAC,
        STREAMING,
        100,
        None,
    );
    let mut second = first.clone();
    second.pack_version = "2.0.0".to_owned();
    second.installed = false;

    let result = select_language_pack(
        &preferences(&["en-AU"]),
        &[first, second],
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(matches!(
        result,
        ModelPackSelection::NeedsUserChoice { alternatives, .. }
            if alternatives.iter().any(|item| item.pack_version == "1.0.0")
                && alternatives.iter().any(|item| item.pack_version == "2.0.0")
    ));
}

#[test]
fn exact_match_is_preferred_over_a_generic_fallback_for_an_earlier_system_language() {
    let packs = [
        candidate(
            "french-generic",
            &["fr"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
        candidate(
            "english-exact",
            &["en-AU"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
    ];

    let result = select_language_pack(
        &preferences(&["fr-FR", "en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(matches!(
        result,
        ModelPackSelection::Selected { pack_id, requested_language, .. }
            if pack_id == "english-exact" && requested_language == tag("en-AU")
    ));
}

#[test]
fn first_supported_exact_language_in_system_preference_order_wins() {
    let packs = [
        candidate(
            "english",
            &["en-AU"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
        candidate(
            "french",
            &["fr-FR"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
    ];

    let result = select_language_pack(
        &preferences(&["fr-FR", "en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(matches!(
        result,
        ModelPackSelection::Selected { pack_id, requested_language, .. }
            if pack_id == "french" && requested_language == tag("fr-FR")
    ));
}

#[test]
fn first_supported_generic_language_fallback_in_system_preference_order_wins() {
    let packs = [
        candidate(
            "english",
            &["en"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
        candidate(
            "french",
            &["fr"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
    ];

    let result = select_language_pack(
        &preferences(&["fr-FR", "en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(matches!(
        result,
        ModelPackSelection::Selected { pack_id, requested_language, .. }
            if pack_id == "french" && requested_language == tag("fr-FR")
    ));
}

#[test]
fn multiple_packs_for_the_first_preferred_language_still_require_a_choice() {
    let packs = [
        candidate(
            "french-one",
            &["fr-FR"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
        candidate(
            "french-two",
            &["fr-FR"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            200,
            None,
        ),
        candidate(
            "english",
            &["en-AU"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            300,
            None,
        ),
    ];

    let result = select_language_pack(
        &preferences(&["fr-FR", "en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(matches!(
        result,
        ModelPackSelection::NeedsUserChoice { alternatives, requested_language }
            if requested_language == tag("fr-FR")
                && alternatives.len() == 2
                && alternatives.iter().all(|item| item.requested_language == tag("fr-FR"))
    ));
}

#[test]
fn refuses_research_or_rights_blocked_packs() {
    let packs = [
        candidate(
            "unapproved",
            &["en-AU"],
            RESEARCH,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
        candidate(
            "rights-blocked",
            &["en-AU"],
            BLOCKED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
    ];

    let result = select_language_pack(
        &preferences(&["en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert_eq!(result, ModelPackSelection::NoApprovedPack);
}

#[test]
fn requires_user_choice_when_multiple_exact_packs_are_approved() {
    let packs = [
        candidate(
            "model-one",
            &["en-AU"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            100,
            None,
        ),
        candidate(
            "model-two",
            &["en-AU"],
            APPROVED,
            false,
            MAC,
            STREAMING,
            200,
            None,
        ),
    ];

    let result = select_language_pack(
        &preferences(&["en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(
        matches!(result, ModelPackSelection::NeedsUserChoice { alternatives, .. } if alternatives.len() == 2)
    );
}

#[test]
fn regional_near_match_never_auto_installs_without_user_choice() {
    let packs = [candidate(
        "en-gb",
        &["en-GB"],
        APPROVED,
        false,
        MAC,
        STREAMING,
        100,
        None,
    )];

    let result = select_language_pack(
        &preferences(&["en-AU"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(matches!(result, ModelPackSelection::NeedsUserChoice { .. }));
}

#[test]
fn does_not_install_a_model_for_a_different_script() {
    let packs = [candidate(
        "zh-hans",
        &["zh-Hans"],
        APPROVED,
        false,
        MAC,
        STREAMING,
        100,
        None,
    )];

    let result = select_language_pack(
        &preferences(&["zh-Hant-TW"]),
        &packs,
        &device(1000, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert_eq!(result, ModelPackSelection::NoMatchingLanguage);
}

#[test]
fn reports_inadequate_download_storage_or_memory() {
    let packs = [candidate(
        "large-pack",
        &["en-AU"],
        APPROVED,
        false,
        MAC,
        STREAMING,
        900,
        Some(800),
    )];

    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &packs,
            &device(899, Some(1000)),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::InsufficientResources
    );
    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &packs,
            &device(1000, Some(799)),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::InsufficientResources
    );
    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &packs,
            &device(1000, None),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::InsufficientResources
    );
}

#[test]
fn reports_platform_and_recognition_mode_incompatibility() {
    let linux = [candidate(
        "linux-only",
        &["en-AU"],
        APPROVED,
        false,
        &[DesktopPlatform::LinuxX64],
        STREAMING,
        100,
        None,
    )];
    let offline_only = [candidate(
        "utterance-only",
        &["en-AU"],
        APPROVED,
        false,
        MAC,
        UTTERANCE,
        100,
        None,
    )];

    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &linux,
            &device(1000, Some(1000)),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::UnsupportedPlatform
    );
    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &offline_only,
            &device(1000, Some(1000)),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::UnsupportedRecognitionMode
    );
}

#[test]
fn rejects_duplicate_pack_id_and_version_descriptors() {
    let pack = candidate(
        "duplicate",
        &["en-AU"],
        APPROVED,
        false,
        MAC,
        STREAMING,
        100,
        None,
    );

    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &[pack.clone(), pack],
            &device(1000, Some(1000)),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::InvalidCatalogue
    );
}

#[test]
fn rejects_duplicate_language_claims_and_zero_size_downloads() {
    let mut duplicate_language = candidate(
        "duplicate-language",
        &["en-AU"],
        APPROVED,
        false,
        MAC,
        STREAMING,
        100,
        None,
    );
    duplicate_language.approved_languages.push(tag("en-AU"));

    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &[duplicate_language],
            &device(1000, Some(1000)),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::InvalidCatalogue
    );

    let zero_size = candidate(
        "zero-size",
        &["en-AU"],
        APPROVED,
        false,
        MAC,
        STREAMING,
        0,
        None,
    );
    assert_eq!(
        select_language_pack(
            &preferences(&["en-AU"]),
            &[zero_size],
            &device(1000, Some(1000)),
            RecognitionMode::Streaming
        ),
        ModelPackSelection::InvalidCatalogue
    );
}

#[test]
fn installed_pack_does_not_require_an_additional_download_space() {
    let packs = [candidate(
        "already-installed",
        &["en-AU"],
        APPROVED,
        true,
        MAC,
        STREAMING,
        10_000,
        None,
    )];

    let result = select_language_pack(
        &preferences(&["en-AU"]),
        &packs,
        &device(0, Some(1000)),
        RecognitionMode::Streaming,
    );

    assert!(matches!(
        result,
        ModelPackSelection::Selected {
            already_installed: true,
            download_size_bytes: 0,
            ..
        }
    ));
}
