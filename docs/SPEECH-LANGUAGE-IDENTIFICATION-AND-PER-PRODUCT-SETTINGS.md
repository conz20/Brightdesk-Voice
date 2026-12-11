# Spoken-language identification and per-product dictation language settings

**Status:** required customer capability; implementation not yet complete or approved for customer use.  
**Applies to:** Brightdesk-Voice and the ten existing Brightdesk desktop products on Windows, macOS and Linux.  
**Tracking:** [issue #48](https://github.com/conz20/Brightdesk-Voice/issues/48).

## 1. Customer outcome

A customer should not have to understand model names, locale codes or speech-recognition technology to set up dictation.

During the first product installation or first-run setup, Brightdesk should suggest suitable language resources, clearly show the verified choices, and let the customer install the language or languages they need. Later, the customer must be able to change the dictation language from Settings inside each individual Brightdesk product.

While dictating, Brightdesk should identify the language actually being spoken when the installed local recognizer supports reliable language identification. The computer's display language is only a setup hint; it must never be treated as proof of the language spoken into the microphone.

This feature must work locally. It must not require an account, cloud speech service, telemetry, subscription, or upload of audio or transcript text.

## 2. Keep three different language concepts separate

1. **System-language preference:** the ordered languages reported by the operating system. This can suggest a useful first-install choice. It does not tell Brightdesk what the person is saying.
2. **Per-product dictation preference:** the language mode and preferred locale saved by the customer in that product's own settings. This is authoritative when the customer locks a language.
3. **Spoken-language identification:** a result produced from microphone audio by a production recognizer or an independently approved local language-identification model. It must include a BCP 47 language tag and confidence information, and must pass the model-specific acceptance policy.

Do not use the system locale, keyboard layout, country, IP address, file contents or a language catalogue entry to pretend that speech has been identified.

## 3. First-install and first-run experience

The setup flow should be simple and should offer useful choices without making language setup a barrier to installing or opening the application.

1. Read the ordered system preferred-language list using the approved OS/Electron adapter. Display the first suitable result as a **suggestion**, with its language name and regional/script variant.
2. Show only language packs that have passed Brightdesk's model, language-quality, licensing, provenance, integrity, platform and delivery approval gates. Show the pack name, language/locale, download size, required storage and supported recognition modes.
3. Let the customer select the suggested language, choose another verified language, add more than one language, or skip and continue. Make it clear that Automatic spoken-language detection is available only when the selected installed model supports it.
4. Download only after the customer's choice and confirmation. Use the official Brightdesk-controlled language-resource channel or a verified offline installer. Verify the trusted signature, manifest, file paths, size limits and SHA-256 digests before atomic installation.
5. If the customer is offline, skips, lacks storage, or has no verified compatible pack, finish installing the application. Explain that the language can be added later in that application's Settings. Never substitute another language silently.
6. On later product installs, detect and reuse the already-installed shared resource. Do not download another copy merely because another Brightdesk product was installed.
7. Preserve the customer's product-specific setting. Installing another product must not overwrite a language that the customer selected in an existing product.

The OS language may be used to preselect a verified choice, but it must never automatically install an unverified model. A customer must be able to inspect and change the suggestion before download.

## 4. Automatic spoken-language identification

### When Automatic is allowed

The shared core already defines the generic contract elements: Automatic versus explicitly Selected language, a LanguageDetection result, confidence values, LanguageResolution, and recognizer capability flags for language identification and code-switching. These are contracts and validation logic; they are not a working speech-language detector.

A production session may use Automatic only when all of the following are true:

- The approved local model explicitly declares spoken-language identification support.
- The exact language/locale is verified for that model, recognition mode, platform and supported audio configuration.
- The model returns a valid language result and confidence through the shared contract.
- The model-specific confidence policy has been calibrated against representative, lawfully usable speech evaluation data.
- The selected resource is installed, integrity-checked and available offline.

A model that only accepts a fixed language code cannot be described as automatically identifying speech. A long language list in a model card, tokenizer, inventory or manifest is not evidence that Brightdesk has verified those languages.

### User choice always wins

- An explicit fixed language selected in the product settings must never be overridden by automatic detection.
- In Automatic mode, accept a detection only when the model-specific confidence policy is met and the exact language is in the verified capabilities of the installed model.
- If detection is missing, uncertain, ambiguous, contradictory, unsupported or below threshold, do not guess. Keep the last explicit product selection where appropriate or ask the customer to choose from verified installed options.
- Do not change languages repeatedly during a sentence because of unstable partial results. Apply language changes at a safe segment/session boundary according to a tested provider policy.
- Do not translate or transliterate speech. Preserve the source language, script, diacritics, combining marks, right-to-left text and regional punctuation.
- Code-switching is available only for a model that explicitly declares it and passes language-pair and segment-level tests. Otherwise, ask the customer to choose a supported language rather than claiming mixed-language support.
- A language that is not installed must not trigger a hidden download during dictation. Offer a clear, user-approved option to add the pack through Settings, then resume only through a deliberate user action.

Low confidence, silence, ordinary pauses and no-match results are normal recognition conditions, not application errors. Do not show alarming error dialogs merely because a language could not be identified.

## 5. Settings in each of the ten products

Every application must provide its own **Settings → Dictation → Language** area:

1. Brightdesk Pages
2. Brightdesk Sheets
3. Brightdesk Decks
4. Brightdesk Notes
5. Brightdesk Database
6. Brightdesk Forms
7. Brightdesk Lists
8. Brightdesk Planner
9. Brightdesk To Do
10. Brightdesk Workspace

Each product must let the customer:

- Choose **Automatic** when the installed recognizer has verified language-identification support, or select and lock a specific verified language/locale.
- See the current language and whether it is automatically identified or manually selected.
- Correct a detected language and keep that correction for that product.
- See installed and available verified language packs, including locale variants, supported recognition modes and download sizes.
- Add a language pack, update it, repair it, or remove it when no installed product is using it.
- See a clear unavailable/not-yet-verified message rather than an invented support claim.

**Preferences are per product.** Changing the default language in Pages must not silently change Sheets, Decks or the other eight products. Each product stores its own preference locally in its normal application settings. Do not create a customer account, cloud profile or cross-product identity system to achieve this.

**Pack files are shared.** The model-resource store is shared across installed Brightdesk products. A pack is downloaded and installed once, then reused by any product whose settings select it. Pack removal must check whether another product is using the resource. Product-specific settings point to the shared pack identifier; they do not contain duplicate model files.

Use a consistent, accessible settings experience across all ten products while keeping each product's setting independent. Every control must work with keyboard and assistive technology, expose its state, use readable language names, and support right-to-left display.

## 6. Shared responsibilities

- **Brightdesk-Voice:** language tags, recognizer capabilities, detection results and confidence, transcript language metadata, session policy, and the stable shared contract.
- **Brightdesk-Resource-Delivery:** official delivery of approved resources, signed manifests, integrity verification and safe updates, without becoming a customer-facing product or a mandatory online runtime service.
- **Each product repository:** its own settings UI, local product preference, setup prompts, language correction/locking, accessibility and product-level tests.
- **Brightdesk-Localization:** reviewed language/locale metadata and approved text/localization resources. A localization entry is not automatically a speech-recognition capability.

Do not duplicate the recognizer or model files in each product. Do not put product document editing or UI actions into the shared Voice engine.

## 7. Verification required before release

### Model and language evidence

For every advertised language, locale, mode and platform, record the exact runtime/model version, weight and training-data provenance, licence and redistribution rights, model hash, supported script/variant, native build requirements, device requirements, measured latency/resource use, and recognition-quality results.

Evaluate with legally usable representative speech and native/fluent-speaker review. Include quiet and noisy conditions, accents, regional variants, names, technical terms, numbers, punctuation, long pauses, short utterances, similar-sounding languages, mixed-language speech and false language switches. Publish no numeric accuracy or confidence claim without measured results and an agreed acceptance threshold.

Australian English (en-AU) must be evaluated as its own requested locale. Never silently label another English variant as Australian English.

### Product and resource tests

- First-install suggestion ordering, alternate choices, multiple languages, skip, offline setup and subsequent product installs.
- Exact/script/region matching, unsupported and ambiguous choices, and explicit user override of Automatic.
- Confidence threshold boundaries, missing detection, unsupported tags, unstable partial detections and safe correction.
- Shared-pack reuse across all ten products, independent per-product preferences, pack reference tracking and safe removal.
- Download cancellation, interrupted transfer, insufficient storage, invalid signature, hash mismatch, revoked key, corrupt pack, atomic install and rollback.
- Offline operation after install; no audio, transcript, embedding, document or preference upload.
- Keyboard and screen-reader operation, clear focus, localization, native scripts and right-to-left layouts.
- Automated tests, GitHub-hosted builds and separate Windows, macOS and Linux microphone/permission/package acceptance.

No language is marked verified until its real recognizer, exact resource, quality tests and applicable platform evidence pass.

## 8. Current status and blockers

The first-install OS-language preference adapter and metadata-only approved-pack selector are included in the draft integration stack based on PR #40. They are not yet connected to the official resource-delivery installer or to all ten product settings.

The core Automatic/LanguageDetection contract exists, but no production local recognizer or model has been admitted and connected to it. The checked-in 363-entry BCP 47 research catalogue currently has zero entries marked verified or usable-with-limitations. The 1,672-entry Omnilingual inventory is research metadata only. It does not confer language support.

The current Sherpa-ONNX and NeMo-Speech.cpp investigations are candidate research, not an approved runtime/model. The published candidate evidence records an Australian-English (en-AU) coverage gap. No first-install model can currently be selected automatically as a verified customer resource.

The ten product settings and resource-management screens, native/product bridge, approved pack delivery, real microphone-to-transcript path, measured per-language quality, offline package closure and Windows/macOS/Linux customer acceptance remain unfinished.

Track implementation and acceptance in [issue #48](https://github.com/conz20/Brightdesk-Voice/issues/48). Keep all work on a review branch and in a draft PR. Do not change main, merge, approve, release or deploy as part of this work.