//! Safe first-install selection of an already-reviewed local language pack.
//!
//! This module does not download, install, inspect or execute model artifacts.
//! It only chooses from descriptors supplied by Brightdesk's verified local
//! resource catalogue. Unapproved model claims are never eligible for selection.

use std::collections::HashSet;

use crate::language_preferences::{LanguageMatch, LanguagePreferences};
use crate::{LanguageTag, RecognitionMode};

/// Supported desktop package targets used by model-pack manifests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopPlatform {
    WindowsX64,
    WindowsArm64,
    MacOsX64,
    MacOsArm64,
    LinuxX64,
    LinuxArm64,
}

/// Review state of a candidate language pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelPackApproval {
    /// The pack is still being evaluated and cannot be installed automatically.
    ResearchCandidate,
    /// Legal or provenance review has blocked distribution.
    BlockedPendingRightsReview,
    /// The exact pack/version has passed review for Brightdesk-controlled local delivery.
    ApprovedForLocalDelivery,
}

/// Metadata for one exact version of a local language pack.
///
/// The resource catalogue must populate this from a verified signed manifest.
/// These values are metadata only; the selector never opens or executes artifacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPackCandidate {
    pub pack_id: String,
    pub pack_version: String,
    pub approval: ModelPackApproval,
    pub installed: bool,
    /// Only canonical BCP 47 tags linked to this exact model in the Brightdesk
    /// language catalogue with `recognition_status = verified` may appear here.
    /// Manifest claims alone, model-claims-coverage, experimental,
    /// usable-with-limitations, and not-yet-tested entries are not eligible
    /// for automatic first-install selection. Limited/experimental models
    /// require a separate explicit-choice UI that surfaces their limitations.
    pub approved_languages: Vec<LanguageTag>,
    pub supported_platforms: Vec<DesktopPlatform>,
    pub supported_modes: Vec<RecognitionMode>,
    pub download_size_bytes: u64,
    pub minimum_ram_bytes: Option<u64>,
}

/// Device information needed before suggesting a pack download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceResources {
    pub platform: DesktopPlatform,
    pub free_storage_bytes: u64,
    /// None means available memory could not be measured; a model with a
    /// declared minimum RAM requirement must then fail closed.
    pub available_memory_bytes: Option<u64>,
}

/// One pack choice shown to a person when automatic selection would be unsafe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPackAlternative {
    pub pack_id: String,
    pub pack_version: String,
    pub requested_language: LanguageTag,
    pub matching_languages: Vec<LanguageTag>,
    pub already_installed: bool,
    pub download_size_bytes: u64,
}

/// Outcome of evaluating the local language-pack catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelPackSelection {
    /// One approved and compatible pack is safe to preselect.
    Selected {
        pack_id: String,
        pack_version: String,
        requested_language: LanguageTag,
        matched_language: LanguageTag,
        already_installed: bool,
        download_size_bytes: u64,
        recognition_mode: RecognitionMode,
    },
    /// More than one viable pack exists, or a regional/script near-match
    /// requires the user to decide explicitly.
    NeedsUserChoice {
        requested_language: LanguageTag,
        alternatives: Vec<ModelPackAlternative>,
    },
    /// The input catalogue is malformed or contains duplicate/empty IDs.
    InvalidCatalogue,
    /// No candidate pack claims an exact or safely compatible language.
    NoMatchingLanguage,
    /// Language claims exist, but none has passed local-delivery approval.
    NoApprovedPack,
    /// Approved language packs exist, but none supports this desktop target.
    UnsupportedPlatform,
    /// Platform-compatible packs do not support the required recognition mode.
    UnsupportedRecognitionMode,
    /// Storage or RAM is insufficient, or the RAM requirement cannot be checked.
    InsufficientResources,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchKind {
    Exact,
    GenericLanguageFallback,
    NeedsUserChoice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ViableMatch {
    kind: MatchKind,
    preference_index: usize,
    alternative: ModelPackAlternative,
    matched_language: Option<LanguageTag>,
}

/// Choose a first-install language pack without guessing or bypassing review.
///
/// The selector requires an explicit recognition mode and device resource
/// snapshot. It only considers packs marked ApprovedForLocalDelivery, and
/// an already-installed pack does not need additional download storage. Exact
/// locale matches outrank generic same-language/same-script packs. Regional or
/// script ambiguity, or multiple otherwise-equivalent packs, requires a choice.
pub fn select_language_pack(
    preferences: &LanguagePreferences,
    packs: &[ModelPackCandidate],
    device: &DeviceResources,
    required_mode: RecognitionMode,
) -> ModelPackSelection {
    if preferences.is_empty() {
        return ModelPackSelection::NoMatchingLanguage;
    }

    let mut seen_pack_versions = HashSet::new();
    for pack in packs {
        let pack_key = format!("{}@{}", pack.pack_id, pack.pack_version);
        let unique_languages: HashSet<&LanguageTag> = pack.approved_languages.iter().collect();
        let unique_platforms: HashSet<&DesktopPlatform> = pack.supported_platforms.iter().collect();
        let unique_modes: HashSet<&RecognitionMode> = pack.supported_modes.iter().collect();

        if pack.pack_id.trim().is_empty()
            || pack.pack_id.trim() != pack.pack_id.as_str()
            || pack.pack_version.trim().is_empty()
            || pack.pack_version.trim() != pack.pack_version.as_str()
            || pack.approved_languages.is_empty()
            || unique_languages.len() != pack.approved_languages.len()
            || pack.supported_modes.is_empty()
            || unique_modes.len() != pack.supported_modes.len()
            || pack.supported_platforms.is_empty()
            || unique_platforms.len() != pack.supported_platforms.len()
            || pack.minimum_ram_bytes == Some(0)
            || (!pack.installed && pack.download_size_bytes == 0)
            || !seen_pack_versions.insert(pack_key)
        {
            return ModelPackSelection::InvalidCatalogue;
        }
    }

    let mut saw_language_claim = false;
    let mut saw_approved_pack = false;
    let mut saw_platform_match = false;
    let mut saw_mode_match = false;
    let mut viable = Vec::new();

    for pack in packs {
        let language_match = preferences.match_supported_languages(&pack.approved_languages);
        let (kind, preference_index, requested_language, matching_languages, matched_language) =
            match language_match {
                LanguageMatch::Exact {
                    requested,
                    supported,
                    preference_index,
                } => (
                    MatchKind::Exact,
                    preference_index,
                    requested,
                    vec![supported.clone()],
                    Some(supported),
                ),
                LanguageMatch::GenericLanguageFallback {
                    requested,
                    supported,
                    preference_index,
                } => (
                    MatchKind::GenericLanguageFallback,
                    preference_index,
                    requested,
                    vec![supported.clone()],
                    Some(supported),
                ),
                LanguageMatch::NeedsUserChoice {
                    requested,
                    candidates,
                    preference_index,
                } => (
                    MatchKind::NeedsUserChoice,
                    preference_index,
                    requested,
                    candidates,
                    None,
                ),
                LanguageMatch::NoCompatibleModel => continue,
            };

        saw_language_claim = true;

        if pack.approval != ModelPackApproval::ApprovedForLocalDelivery {
            continue;
        }
        saw_approved_pack = true;

        if !pack.supported_platforms.contains(&device.platform) {
            continue;
        }
        saw_platform_match = true;

        if !pack.supported_modes.contains(&required_mode) {
            continue;
        }
        saw_mode_match = true;

        let required_storage = if pack.installed {
            0
        } else {
            pack.download_size_bytes
        };
        if required_storage > device.free_storage_bytes
            || pack.minimum_ram_bytes.is_some_and(|minimum| {
                device
                    .available_memory_bytes
                    .is_none_or(|available| available < minimum)
            })
        {
            continue;
        }

        viable.push(ViableMatch {
            kind,
            preference_index,
            alternative: ModelPackAlternative {
                pack_id: pack.pack_id.clone(),
                pack_version: pack.pack_version.clone(),
                requested_language,
                matching_languages,
                already_installed: pack.installed,
                download_size_bytes: required_storage,
            },
            matched_language,
        });
    }

    let selected_class = if viable.iter().any(|entry| entry.kind == MatchKind::Exact) {
        Some(MatchKind::Exact)
    } else if viable
        .iter()
        .any(|entry| entry.kind == MatchKind::GenericLanguageFallback)
    {
        Some(MatchKind::GenericLanguageFallback)
    } else if viable
        .iter()
        .any(|entry| entry.kind == MatchKind::NeedsUserChoice)
    {
        Some(MatchKind::NeedsUserChoice)
    } else {
        None
    };

    if let Some(selected_class) = selected_class {
        let best_preference_index = viable
            .iter()
            .filter(|entry| entry.kind == selected_class)
            .map(|entry| entry.preference_index)
            .min()
            .expect("selected class has at least one viable match");
        let mut matches: Vec<ViableMatch> = viable
            .into_iter()
            .filter(|entry| {
                entry.kind == selected_class && entry.preference_index == best_preference_index
            })
            .collect();

        if matches.len() == 1 && selected_class != MatchKind::NeedsUserChoice {
            let entry = matches.remove(0);
            return ModelPackSelection::Selected {
                pack_id: entry.alternative.pack_id,
                pack_version: entry.alternative.pack_version,
                requested_language: entry.alternative.requested_language,
                matched_language: entry
                    .matched_language
                    .expect("non-ambiguous match has a selected language"),
                already_installed: entry.alternative.already_installed,
                download_size_bytes: entry.alternative.download_size_bytes,
                recognition_mode: required_mode,
            };
        }

        let requested_language = matches
            .first()
            .map(|entry| entry.alternative.requested_language.clone())
            .unwrap_or_else(|| preferences.entries()[0].tag().clone());
        return ModelPackSelection::NeedsUserChoice {
            requested_language,
            alternatives: matches.into_iter().map(|entry| entry.alternative).collect(),
        };
    }

    if !saw_language_claim {
        ModelPackSelection::NoMatchingLanguage
    } else if !saw_approved_pack {
        ModelPackSelection::NoApprovedPack
    } else if !saw_platform_match {
        ModelPackSelection::UnsupportedPlatform
    } else if !saw_mode_match {
        ModelPackSelection::UnsupportedRecognitionMode
    } else {
        ModelPackSelection::InsufficientResources
    }
}
