# Multilingual language coverage

**Status:** mandatory product requirement and active engineering work. Coverage is not complete until each language/locale has recorded evidence.

## Objective

Brightdesk-Voice must be designed to support the widest practical range of the world's spoken languages, not just English or a small set of major commercial languages. The long-term goal is to make dictation useful across living languages, regional variants, and communities that are commonly under-served by speech-recognition systems.

No language should be ruled out simply because it is uncommon, has fewer training datasets, or uses a different writing system. Where reliable local recognition is not yet available, record the gap openly and keep the architecture ready for a future model or language resource.

This is an ambitious coverage goal, not a claim that every language is currently supported. Model availability, audio data, training-data rights, accuracy, and device requirements differ significantly.

## What multilingual means

The engine and product adapters must handle:

- **Language choice:** user-selected language, automatic language identification where reliable, and a clear way to correct the detected language.
- **Locales and dialects:** regional spelling, vocabulary, pronunciation, accents, and variants (for example, en-AU vs en-US, pt-BR vs pt-PT, and regional Arabic varieties).
- **Multiple scripts:** Latin, Cyrillic, Greek, Arabic, Hebrew, Devanagari, Bengali, Gurmukhi, Gujarati, Tamil, Telugu, Kannada, Malayalam, Thai, Lao, Khmer, Myanmar, Ethiopic, Georgian, Armenian, Han characters, Hiragana, Katakana, Hangul, and other writing systems.
- **Right-to-left text:** correct logical text order, bidirectional handling, punctuation placement, and cursor behavior for Arabic, Hebrew, Persian, Urdu, and other RTL languages.
- **Diacritics and combining marks:** preserve accents, tone marks, vowel marks, and other orthographic distinctions. Use Unicode-safe normalization without damaging the user's chosen spelling.
- **Language-specific formatting:** punctuation, spacing, capitalization, dates, numbers, decimal separators, measurement units, quotation marks, and paragraph rules must follow the selected locale. Do not apply English rules globally.
- **Code-switching:** support speech that moves between languages in one phrase or conversation where the selected model can do so; otherwise let the user select a language or correct a segment without losing the original words.
- **Names and specialist vocabulary:** connect the recognition pipeline to approved Brightdesk dictionaries and user-controlled vocabulary lists without uploading content.
- **Offline use:** once the required approved language model/resources are installed, recognition must run without a network connection.
- **Accessibility:** support clear language selection and correction, readable language names, keyboard access, and screen-reader labels. Do not rely on flags as the only language indicator.

## Language inventory and coverage registry

Maintain a versioned registry containing every language and locale evaluated, including:

1. Canonical language name and endonym (where available).
2. BCP 47 language tag, with script and region subtags when applicable.
3. Alternative names, dialects, and recognised variants.
4. Supported model(s) and exact model/resource versions.
5. Whether language identification is available and how reliable it is.
6. Supported mode: streaming, phrase/utterance, or offline file only.
7. Tested operating systems and hardware classes.
8. Evaluation corpus provenance, rights, and consent.
9. Recognition quality by locale, accent, noise condition, and speaking style.
10. Known failure modes, limitations, and last verification date.
11. Whether punctuation, formatting, and dictionary resources are available.
12. Resource size, RAM/CPU/GPU needs, licence, notices, and offline delivery status.

A language must never be labelled fully supported just because a model lists it as an input. Require representative testing with native or fluent speakers and publish the limitation level.

## Coverage levels

Use clear evidence-based levels:

- **Verified:** model/resource rights are checked; native or fluent speakers have reviewed a representative test set; accuracy and lifecycle thresholds pass on supported platforms.
- **Usable with limitations:** technically available, but quality, dialect, noise, vocabulary, or locale coverage has known gaps. Explain these clearly.
- **Experimental:** model is being evaluated; not a customer-facing support claim.
- **Not yet available:** no model/resource or sufficient evidence yet. Keep the language on the gap list rather than implying support.

Coverage levels apply separately to language, locale, dialect, mode, and operating system. One verified locale does not verify every dialect or region of that language.

## Model strategy

Do not rely on one English-only model. Use a provider-neutral recognition interface and an approved collection of model/resource packs:

- An English-only model may be retained as a performance baseline, but it must not be the only dictation model.
- Multilingual models can provide broader initial coverage, subject to exact model and training-data rights.
- Language-specific and regional models may be selected when they provide materially better accuracy or support for an under-served language.
- Multiple models may coexist. Select by explicit user preference, declared language, capability metadata, device resources, and measured quality.
- Automatic language identification must be confidence-aware. When uncertain, ask for or retain the user's selected language rather than silently guessing.
- Model fallback must not silently translate, transliterate, or change the spoken language.

The first research targets include multilingual Whisper models and multilingual Sherpa-ONNX model families. Current Sherpa-ONNX documentation lists a Qwen3-ASR 0.6B model for 30 named languages, and other current model documentation describes multilingual streaming model variants. These are research leads only: model-weight licence, upstream training data, security, performance, packaging, and offline delivery must be reviewed independently.

## Sign languages

Sign languages are full languages, but microphone-based speech recognition cannot recognise signing. Sign-language support requires a separate, camera-based visual-language capability, an explicit consent/privacy design, suitable signed-language datasets and model rights, and its own human-reviewed evaluation. Do not claim that spoken-language dictation coverage includes sign languages. Keep this as a separate accessibility research track rather than mislabelling it as ASR.

## Privacy, rights, and local resources

- No audio, transcript, language selection, or document text may be sent to a cloud service.
- No telemetry or analytics may record language choices or speech content.
- Model and dataset rights must be verified independently for every resource.
- Build-time dependencies and native libraries must be pinned, hashed, documented, and reproducible.
- Model packs must be distributed through the Brightdesk-controlled language-resource process or included in a verified offline package.
- No model may fetch updates or arbitrary files from third-party hosts during ordinary dictation.
- Users must be able to use installed language resources offline and know which resources are installed.

## Initial model research evidence

- OpenAI Whisper's model card describes multilingual recognition and reports training data covering 98 different languages. It also explains that quality correlates with the amount of training data for a language: https://github.com/openai/whisper/blob/main/model-card.md
- Whisper's official README distinguishes English-only checkpoints (for example, `tiny.en`) from multilingual checkpoints (for example, `tiny`, `base`, `small`, and larger variants): https://github.com/openai/whisper
- Sherpa-ONNX's Qwen3-ASR 0.6B documentation names 30 languages and multiple Chinese regional varieties: https://k2-fsa.github.io/sherpa/onnx/qwen3-asr/pretrained.html
- Sherpa-ONNX publishes a growing catalogue of online and offline ASR models, including language-specific and multilingual candidates: https://k2-fsa.github.io/sherpa/onnx/pretrained_models/index.html

These sources establish model research directions, not Brightdesk support guarantees or model redistribution rights.

## Acceptance requirements

- [ ] The model interface supports language and locale metadata rather than hard-coding English.
- [ ] The language picker uses readable native names and searchable text, not flags alone.
- [ ] The user can select, lock, and change the dictation language.
- [ ] Automatic detection can be disabled and exposes uncertainty safely.
- [ ] Text is preserved in its native script, including RTL and combining marks.
- [ ] Locale-specific punctuation and formatting are tested.
- [ ] Code-switching behavior is defined and tested for every model that claims it.
- [ ] Language resources install/update through Brightdesk-controlled sources and work offline.
- [ ] The coverage registry contains measured quality and limitations for each supported locale.
- [ ] Lower-resource, indigenous, and regional languages have an active gap and evaluation process.
- [ ] Sign-language support is described separately and is never falsely counted as microphone dictation.
