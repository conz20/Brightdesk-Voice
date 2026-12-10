# First-install language detection and automatic model setup

**Status:** specification, Electron/Rust locale adapters, and metadata-only model-pack selector added; not yet resource-delivery-integrated, product-integrated or platform-verified.
**Applies to:** the shared Brightdesk-Voice runtime used by the ten Brightdesk products on Windows, macOS and Linux.

## Goal

On the first installation of any Brightdesk product, detect the computer user's preferred language, select the best matching Brightdesk dictation language resource, and offer to install it as part of setup. Install a shared resource once and make it available to all ten products. Do not make users find and configure a language pack before they can start.

This is a convenience default, not an assumption about a person's identity or spoken language. The computer's display language may differ from the language they speak. Always show the detected choice, let the person change it, and make later language changes easy.

## First-install experience

The supplementary Omnilingual ASR inventory is not used directly for locale matching. Its 1,672 upstream model identifiers have no canonical BCP 47 tags and are explicitly marked as not-yet-mapped and not verified Brightdesk recognition support. The selector may consider only reviewed BCP 47 language claims attached to an already-approved, signed local model-pack manifest.

## Recognition-quality gate for automatic selection

A signed manifest and an independently reviewed redistribution licence are necessary, but they do not prove recognition quality. Never build `ModelPackCandidate.approved_languages` from `manifest.language_claims` alone.

The local resource-catalogue adapter must intersect all three sources before populating `approved_languages`:
1. the manifest must be schema-valid, marked `approved-for-local-delivery`, signed by an active Brightdesk-trusted Ed25519 key, and all artifact files must pass size and SHA-256 verification;
2. the manifest must claim the same canonical BCP 47 tag; and
3. the Brightdesk language-coverage catalogue must link that exact model ID to that exact language with `recognition_status: verified`, supported recognition mode and platform evidence.

Only a language marked `verified` may be placed in `approved_languages` for automatic first-install selection. A `usable-with-limitations` language may be offered only through an explicit user choice that displays its limitations. `experimental`, `model-claims-coverage`, `not-yet-tested`, and `not-yet-available` entries must never be auto-selected or described as supported. Manifest metadata itself cannot assert `verified`.

The current checked-in catalogue snapshot (reviewed 13 November 2026) has 363 language entries: 262 `not-yet-tested`, 101 `model-claims-coverage`, and **zero** `verified` or `usable-with-limitations` entries. Its six model profiles are one prototype baseline, three research candidates, and two rights-blocked candidates; every profile has platform verification `not-assessed`. Therefore, **no model is currently eligible for automatic first-install selection**. The first-install experience must offer a clear choose/skip/add-later path rather than automatically selecting an unverified recognizer.


1. Read only the operating system's declared preferred UI-language list and locale preferences. Do not inspect documents, browser history, contacts, keyboard contents, microphone audio or other personal content.
2. Resolve the preferred locale to a canonical BCP 47 tag using the current IANA Language Subtag Registry and Unicode CLDR data. Preserve script and region distinctions such as `zh-Hans`, `zh-Hant`, `pt-BR`, `pt-PT`, and `en-AU`.
3. Match that locale against the Brightdesk-controlled language catalogue and approved model-pack manifest. Prefer an exact language-script-region match; then a compatible script/region variant; then a broader language model only when its documented capabilities cover the request.
4. Select the best approved local model for the device using measured quality, supported recognition mode, CPU/RAM/storage requirements and platform compatibility. Do not choose a model solely because its language list is long.
5. Show a short setup summary with the detected language name (and locale), model/resource name, download size, required disk space, and whether it supports live streaming or phrase-based dictation. The matching language pack is preselected by default. The user can install it, change it, or skip and do this later.
6. Download only from Brightdesk-controlled resource delivery, verify the signed manifest, signature, hashes, size, paths, licence status and platform compatibility, then install atomically. Never execute model files as programs.
7. Make the resource available to every installed Brightdesk product through one shared per-user resource store. Do not download ten copies for ten applications.
8. If the computer is offline, the pack is unavailable, storage is insufficient, or verification fails, finish installing the application without the pack and explain how to add it later. Never silently substitute a different language.
9. On later product installs, reuse the existing language resource and saved user preference. Do not repeat the download or overwrite a manually selected language.
10. On first dictation, provide a simple way to confirm or change the speech language. Automatic spoken-language identification may suggest a language only when the selected model supports it and confidence is adequate; otherwise retain the user's chosen language.

## Operating-system language detection

Use Electron's cross-platform main-process API as the primary source, then pass its ordered list into the provider-neutral Rust language-preference resolver.

- **Electron (Windows, macOS and Linux):** after `app.whenReady()`, call `app.getPreferredSystemLanguages()`. This API is present in the exact Electron **45.6.0** release currently pinned by Brightdesk Pages; see the [Electron 45.6.0 app API documentation](https://github.com/electron/electron/blob/v45.6.0/docs/api/app.md#appgetpreferredsystemlanguages). It returns the preferred system languages from most to least preferred. Electron maps this to Windows `GlobalizationPreferences` (with a fallback to `GetSystemPreferredUILanguages`), macOS `NSLocale.preferredLanguages`, and Linux `g_get_language_names`. The helper at `adapters/electron/system-language-preferences.mjs` validates the API result and preserves order and tag identity. Do not substitute `app.getLocale()` or `app.getSystemLocale()`: those describe application/system locale and may not match the user's preferred languages.
- **Rust core:** `LanguagePreferences::from_ordered_tags(LanguagePreferenceSource::Electron, ...)` validates BCP 47 structure, removes malformed/duplicate entries and preserves exact preference order. The core does not call OS APIs or access the network.
- **Linux non-Electron fallback:** `from_linux_environment` accepts explicitly supplied `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG` values, observes GNU gettext priority rules, and handles C/POSIX and known script modifiers. It is a fallback for non-Electron hosts, not the primary desktop path.

Return only the ordered locale candidates, source and detection status. Do not store a machine fingerprint. Do not transmit locale preferences to Brightdesk or any third party.

## Language matching and fallback rules

- Exact BCP 47 match wins when an approved model supports that exact locale.
- Exact matches are considered before generic same-language fallbacks across the ordered preference list. Within the same match class, the first operating-system preference wins; if multiple approved packs match that same preferred language equally, ask the user to choose rather than guessing.
- If no exact model exists, prefer the same language and script, then a documented compatible regional variant.
- Never infer a language tag from a Glottolog code, country, flag, keyboard layout or IP address.
- Never collapse distinct languages into a macrolanguage merely to make a match.
- Never silently translate, transliterate or change the spoken language.
- If several preferred languages are configured, preselect the first supported one and show other supported preferences as optional additions.
- If the locale is unsupported, keep the locale visible in the catalogue as not-yet-available and offer the closest explicitly documented alternative only as a user choice.
- Language identification and transcription are separate capabilities. Do not claim automatic detection for a model that requires a fixed language code.

## Language-pack delivery and update behavior

- Language resources are versioned, signed, size-bounded and delivered only from official Brightdesk-controlled endpoints or a verified offline installer.
- The application must work without network access after installation. Network access is used only for official Brightdesk update and language-resource discovery/download/update.
- The initial Rust selector accepts already-verified pack metadata and will only preselect a uniquely matching pack marked approved for local delivery. It checks supported platform, required recognition mode, free storage and available RAM; ambiguous options require the user's choice. The selector does not parse manifests, download or install files.
- Downloads are resumable where safe, integrity-checked before installation, and installed atomically. A failed update leaves the previous working pack untouched.
- Show progress, size, cancellation and failure reasons. Never download in the background without a visible setup choice.
- Keep model weights, tokenizers, dictionaries, punctuation resources and locale metadata separately identified in the manifest.
- A runtime/model licence does not automatically grant model-weight, corpus, conversion or redistribution rights. Each artifact must pass its own review.
- Do not use a cloud speech service. Microphone audio and transcripts remain on the device and are never uploaded.

## Shared-resource behavior across the ten products

The first Brightdesk product installed performs the language setup. Other product installers detect the existing Brightdesk Voice resource store and reuse it. Each product keeps its own user-facing dictation control and insertion behavior, but language selection, model installation and updates are shared. Uninstalling one product must not remove a pack still used by another product. Removing all Brightdesk products may offer to remove shared language packs.

## Required tests

- Electron adapter tests and platform acceptance tests for Windows, macOS and Linux, including ordered preferred languages, API readiness, missing/malformed values, C/POSIX fallback, script variants and regional variants.
- Matching tests for exact, script-compatible, region-compatible, unsupported and ambiguous locales.
- Model-pack selector tests for approval status, exact versus generic matches, ambiguous regional variants, platform/mode compatibility, RAM/storage limits and reuse of an already-installed pack.
- Tests proving user-selected preferences always override later automatic suggestions.
- Tests proving that the same pack is installed once and reused by all ten products.
- Offline, low-disk-space, interrupted-download, invalid-signature, hash-mismatch, expired/revoked-key and rollback tests.
- Tests proving no audio, transcript, locale preference or document content is sent over the network.
- Installer acceptance tests on supported Windows, macOS and Linux versions.
- Accessibility checks for keyboard-only operation, screen readers, readable language names and right-to-left display.

## Acceptance criteria

This work is complete only when first-install detection and pack installation pass on all three desktop operating systems, use the official Brightdesk resource channel, preserve manual choices, install shared resources once, and pass the security, privacy, accessibility and recovery tests above. A locale appearing in a catalogue is not proof that a recognizer supports it.

## Related research

- [Multilingual language coverage](LANGUAGE-COVERAGE.md)
- [Model-pack manifest policy](MODEL-PACK-MANIFEST.md)
- [Global language inventory](GLOBAL-LANGUAGE-INVENTORY.md)
- [Omnilingual ASR candidate inventory](OMNILINGUAL-ASR-CANDIDATE-INVENTORY.md)
- [Sherpa-ONNX candidate audit](SHERPA-ONNX-2.0.1-CANDIDATE-AUDIT.md)

