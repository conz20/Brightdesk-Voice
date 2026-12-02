//! System language-preference parsing and safe local-model matching.
//!
//! Platform-specific code reads the operating system's preferred-language
//! settings and passes the ordered values into this module. This module does
//! not inspect personal content, access the network, or load/install models.

use std::collections::HashSet;

use crate::LanguageTag;

/// Origin of a preferred-language entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanguagePreferenceSource {
    /// Ordered preferred-system-language list supplied by Electron's main process.
    /// Electron delegates to native Windows, macOS, and Linux locale APIs.
    Electron,
    /// Ordered user-preferred UI languages supplied directly by Windows.
    Windows,
    /// Ordered preferred languages supplied by macOS Foundation.
    MacOs,
    /// GNU gettext LANGUAGE priority list on Linux.
    LinuxLanguageList,
    /// Linux LC_ALL locale.
    LinuxLcAll,
    /// Linux LC_MESSAGES locale.
    LinuxLcMessages,
    /// Linux LANG locale.
    LinuxLang,
}

/// One validated language preference, retaining where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguagePreference {
    tag: LanguageTag,
    source: LanguagePreferenceSource,
}

impl LanguagePreference {
    /// Returns the canonical-case BCP 47 language tag.
    pub fn tag(&self) -> &LanguageTag {
        &self.tag
    }

    /// Returns the operating-system setting that supplied this preference.
    pub fn source(&self) -> LanguagePreferenceSource {
        self.source
    }
}

/// Ordered system language preferences, with invalid and duplicate tags removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LanguagePreferences {
    entries: Vec<LanguagePreference>,
}

impl LanguagePreferences {
    /// Parses an ordered list of BCP 47 tags from a platform API.
    ///
    /// Invalid tags are ignored. The first occurrence of a language tag wins,
    /// preserving the operating system's preference order.
    pub fn from_ordered_tags<I, S>(
        source: LanguagePreferenceSource,
        values: I,
    ) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut result = Self::default();
        for value in values {
            if let Ok(tag) = LanguageTag::parse(value.as_ref()) {
                result.push(tag, source);
            }
        }
        result
    }

    /// Builds preferences from the Linux locale environment.
    ///
    /// GNU gettext's LANGUAGE list takes priority for message-language
    /// preferences, but it is ignored when the effective locale is C/POSIX.
    /// LC_ALL overrides LC_MESSAGES and LANG; otherwise LC_MESSAGES overrides
    /// LANG. The active locale is retained after LANGUAGE entries as a fallback.
    ///
    /// The caller supplies values read from its process environment so this
    /// function remains deterministic and does not read ambient process state.
    pub fn from_linux_environment(
        language: Option<&str>,
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        let active_locale = non_empty(lc_all)
            .map(|value| (value, LanguagePreferenceSource::LinuxLcAll))
            .or_else(|| {
                non_empty(lc_messages)
                    .map(|value| (value, LanguagePreferenceSource::LinuxLcMessages))
            })
            .or_else(|| {
                non_empty(lang).map(|value| (value, LanguagePreferenceSource::LinuxLang))
            });

        let Some((active_value, active_source)) = active_locale else {
            return Self::default();
        };

        if is_c_locale(active_value) {
            return Self::default();
        }

        let mut result = Self::default();

        if let Some(priority_list) = non_empty(language) {
            for value in priority_list.split(':') {
                if let Some(tag) = parse_linux_locale(value) {
                    result.push(tag, LanguagePreferenceSource::LinuxLanguageList);
                }
            }
        }

        if let Some(tag) = parse_linux_locale(active_value) {
            result.push(tag, active_source);
        }

        result
    }

    /// Returns the ordered, validated preferences.
    pub fn entries(&self) -> &[LanguagePreference] {
        &self.entries
    }

    /// Returns true when no usable system language was supplied.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Matches preferences to languages declared by an installed local model.
    ///
    /// Exact matches across the full preference list are considered first.
    /// A locale-specific preference may fall back to a language-only model
    /// when language and script are identical. Different regional models, or
    /// missing/ambiguous script information, require an explicit user choice.
    /// Different primary languages and conflicting scripts are never merged.
    pub fn match_supported_languages(
        &self,
        supported: &[LanguageTag],
    ) -> LanguageMatch {
        for (preference_index, preference) in self.entries.iter().enumerate() {
            if supported.contains(&preference.tag) {
                return LanguageMatch::Exact {
                    requested: preference.tag.clone(),
                    supported: preference.tag.clone(),
                    preference_index,
                };
            }
        }

        for (preference_index, preference) in self.entries.iter().enumerate() {
            let requested = tag_parts(&preference.tag);
            let mut generic_matches = Vec::new();
            let mut requires_choice = Vec::new();

            for candidate in supported {
                let candidate_parts = tag_parts(candidate);
                if requested.language != candidate_parts.language
                    || requested.extlangs != candidate_parts.extlangs
                {
                    // An extended-language subtag is part of the requested
                    // identity. Never fall back to its broader prefix language.
                    continue;
                }

                match (requested.script, candidate_parts.script) {
                    (Some(requested_script), Some(candidate_script))
                        if requested_script != candidate_script =>
                    {
                        // Conflicting writing systems must never be substituted.
                        continue;
                    }
                    (None, Some(_)) | (Some(_), None) => {
                        // One side lacks script information: do not guess.
                        requires_choice.push(candidate.clone());
                        continue;
                    }
                    _ => {}
                }

                if !requested.suffix.is_empty() || !candidate_parts.suffix.is_empty() {
                    // Do not erase variants, Unicode extensions or private-use
                    // subtags to make a generic model appear compatible.
                    requires_choice.push(candidate.clone());
                    continue;
                }

                if requested.region.is_some() && candidate_parts.region.is_none() {
                    generic_matches.push(candidate.clone());
                } else if requested.region != candidate_parts.region {
                    requires_choice.push(candidate.clone());
                } else {
                    // Same language/script/region components but a non-identical
                    // tag (for example, a variant or extension) is not silently
                    // treated as exact.
                    requires_choice.push(candidate.clone());
                }
            }

            if generic_matches.len() == 1 {
                return LanguageMatch::GenericLanguageFallback {
                    requested: preference.tag.clone(),
                    supported: generic_matches.remove(0),
                    preference_index,
                };
            }
            if generic_matches.len() > 1 {
                requires_choice.extend(generic_matches);
            }

            let mut seen_candidates = HashSet::new();
            requires_choice.retain(|candidate| seen_candidates.insert(candidate.clone()));
            if !requires_choice.is_empty() {
                return LanguageMatch::NeedsUserChoice {
                    requested: preference.tag.clone(),
                    candidates: requires_choice,
                    preference_index,
                };
            }
        }

        LanguageMatch::NoCompatibleModel
    }

    fn push(&mut self, tag: LanguageTag, source: LanguagePreferenceSource) {
        if self.entries.iter().any(|entry| entry.tag == tag) {
            return;
        }
        self.entries.push(LanguagePreference { tag, source });
    }
}

/// Result of matching an operating-system preference to one model catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageMatch {
    /// The installed model declares the exact preferred BCP 47 tag.
    Exact {
        requested: LanguageTag,
        supported: LanguageTag,
        preference_index: usize,
    },
    /// A locale-specific preference uses a same-language, same-script model
    /// without a region subtag.
    GenericLanguageFallback {
        requested: LanguageTag,
        supported: LanguageTag,
        preference_index: usize,
    },
    /// A related model exists, but selecting it would require guessing a
    /// regional or script distinction. The installer must ask the user.
    NeedsUserChoice {
        requested: LanguageTag,
        candidates: Vec<LanguageTag>,
        preference_index: usize,
    },
    /// No installed model declares an exact or safely compatible language.
    NoCompatibleModel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TagParts<'a> {
    language: &'a str,
    extlangs: Vec<&'a str>,
    script: Option<&'a str>,
    region: Option<&'a str>,
    suffix: Vec<&'a str>,
}

fn tag_parts(tag: &LanguageTag) -> TagParts<'_> {
    let parts: Vec<&str> = tag.as_str().split('-').collect();
    let language = parts.first().copied().unwrap_or_default();
    let mut index = 1;
    let mut extlangs = Vec::new();

    // Keep every extlang in the comparison identity. Skipping these without
    // retaining them could collapse a specific language into a macrolanguage.
    if language.len() <= 3 {
        while index < parts.len()
            && parts[index].len() == 3
            && parts[index].bytes().all(|byte| byte.is_ascii_alphabetic())
            && extlangs.len() < 3
        {
            extlangs.push(parts[index]);
            index += 1;
        }
    }

    let script = if index < parts.len()
        && parts[index].len() == 4
        && parts[index].bytes().all(|byte| byte.is_ascii_alphabetic())
    {
        let value = parts[index];
        index += 1;
        Some(value)
    } else {
        None
    };

    let region = if index < parts.len()
        && ((parts[index].len() == 2
            && parts[index].bytes().all(|byte| byte.is_ascii_alphabetic()))
            || (parts[index].len() == 3
                && parts[index].bytes().all(|byte| byte.is_ascii_digit())))
    {
        let value = parts[index];
        index += 1;
        Some(value)
    } else {
        None
    };

    TagParts {
        language,
        extlangs,
        script,
        region,
        suffix: parts[index..].to_vec(),
    }
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn is_c_locale(value: &str) -> bool {
    let trimmed = value.trim();
    let without_codeset = trimmed
        .split_once('.')
        .map_or(trimmed, |(base, _)| base);
    let base = without_codeset
        .split_once('@')
        .map_or(without_codeset, |(base, _)| base);
    base.eq_ignore_ascii_case("C") || base.eq_ignore_ascii_case("POSIX")
}

fn parse_linux_locale(value: &str) -> Option<LanguageTag> {
    let value = value.trim();
    if value.is_empty() || is_c_locale(value) {
        return None;
    }

    let (without_modifier, modifier) = match value.split_once('@') {
        Some((base, modifier)) => (base, Some(modifier)),
        None => (value, None),
    };
    let without_codeset = without_modifier.split('.').next().unwrap_or_default();
    let base = without_codeset.replace('_', "-");
    if base.is_empty() {
        return None;
    }

    let mut subtags: Vec<String> = base.split('-').map(str::to_owned).collect();

    if let Some(modifier) = modifier {
        let script = match modifier.to_ascii_lowercase().as_str() {
            "latin" => Some("Latn"),
            "cyrillic" => Some("Cyrl"),
            _ => None,
        };
        if let Some(script) = script {
            if subtags.len() >= 2 {
                let language = subtags.remove(0);
                let region = subtags.pop();
                subtags = vec![language, script.to_owned()];
                if let Some(region) = region {
                    subtags.push(region);
                }
            } else if let Some(language) = subtags.first().cloned() {
                subtags = vec![language, script.to_owned()];
            }
        } else {
            // Locale modifiers can change spelling/script conventions. Unknown
            // modifiers are not discarded because doing so could pick the wrong
            // model silently.
            return None;
        }
    }

    LanguageTag::parse(&subtags.join("-")).ok()
}
