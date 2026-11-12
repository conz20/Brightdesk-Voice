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

## Separate world-language discovery index

The machine-readable ASR coverage catalogue and the discovery index answer different questions:

- `data/glottolog-languoid-inventory.json` is a source-attributed manifest for Glottolog 5.4. Its numbered data shards contain 27,275 records across language families, languages and dialects.
- The Glottolog 5.4 snapshot classifies 7,685 records as **Spoken L1 Language** and 228 as **Sign Language**. These are taxonomy counts, not Brightdesk recognition claims.
- The index also retains pidgins, artificial languages, speech registers, unclassifiable records and bookkeeping entries. Read each record's `level` and `category`; do not treat every row as a spoken language.
- Glottocodes are source identifiers, **not BCP 47 language tags**. Do not infer BCP 47 tags or model support from a Glottocode.
- Sign languages remain in the discovery index but are not microphone-ASR inputs. They require a separate, consent-led visual-language workstream.
- ISO 639-3 code columns and geographic coordinates are deliberately omitted from this Brightdesk export.

The snapshot is derived from Glottolog 5.4, released 10 November 2026, under **CC BY 4.0**. Required attribution:

> Hammarström, Harald & Forkel, Robert & Haspelmath, Martin & Bank, Sebastian. 2026. *Glottolog 5.4*. Leipzig: Max Planck Institute for Evolutionary Anthropology.

Sources: [Glottolog 5.4 data](https://github.com/glottolog/glottolog-cldf/tree/v5.4/cldf), [release](https://github.com/glottolog/glottolog-cldf/releases/tag/v5.4), and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The snapshot records the exact Git blob SHA-1 identifiers for its two source CSV files. The developer-only refresh command is `npm run import:glottolog -- --refresh-glottolog-v5.4`; the explicit flag is required before any source data is downloaded, and both pinned source hashes are verified. It is never run at customer install or runtime and does not download speech models, audio or transcripts. The importer writes all new shards and the manifest into a staging directory before replacing the current snapshot. If publishing fails, it restores the previous data directory and manifest; if rollback is incomplete, it retains the recovery files and reports their location.

This is a reference source, not proof that every community variety, preferred endonym or sign language has been comprehensively enumerated. Continue recording omissions and preferred names through reviewed evidence rather than silently expanding model support.

## Language inventory and coverage registry

Maintain a versioned, machine-readable registry containing every language and locale evaluated. The current inventory is deliberately marked **living-language-inventory-in-progress**; it is not exhaustive and does not pretend that the listed languages are already verified. The [machine-readable catalogue](../data/language-coverage.json) currently contains 363 distinct BCP 47 entries: 101 have model language-code claims and 262 are evaluation targets without a linked model claim. It draws on 340 distinct locale identifiers across Common Voice Scripted Speech v27.0 (295 locales) and Spontaneous Speech v5.0 (80 locales; 35 locales occur in both). The [speech-corpus inventory](../data/speech-corpus-inventory.json) stores the separate per-locale evaluation metadata. The registry and its [JSON Schema](../schemas/language-coverage.schema.json) must continue to grow toward a fuller living-language inventory. Each entry must include:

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

### Identifier and source-data policy

- Use **IETF BCP 47** language tags for engine APIs and saved preferences. The [IANA Language Subtag Registry](https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry) is authoritative for registered subtags and explicit deprecated-tag preferred values. Preserve a valid, specific language subtag even when IANA lists its broader macrolanguage (for example, `kmr` Northern Kurdish is related to `ku` Kurdish; `mhr` Eastern Mari to `chm` Mari; `bxk` Bukusu to `luy`; and `gya` Northwest Gbaya to `gba`). Do not replace a specific language identifier with its macrolanguage because a locale library returns a display-name alias. Apply an IANA Preferred-Value only when the registry marks the source subtag deprecated and supplies that value.
- Use **Unicode CLDR 49** for localized language and script display names, likely subtags, script and writing-direction metadata, and locale-specific formatting. CLDR uses BCP 47-based identifiers and supplies important language and locale infrastructure: https://cldr.unicode.org/ and https://cldr.unicode.org/downloads/cldr-49
- Use **ISO 639-3** as a language-discovery and cross-reference source for individual languages, including living, extinct and ancient identifiers. Do not mirror the raw SIL code tables or expose them as a downloadable data export. SIL's terms allow incorporation into software with attribution but require that the product not provide a means to redistribute the code set. Any import or redistribution must retain the required attribution and be checked against the current SIL terms: https://iso639-3.sil.org/code_tables/download_tables
- Keep language identity distinct from writing script, locale, dialect, and model support. Do not assume that a base language code means all locales or scripts are supported.
- Preserve endonyms and alternative names where their data source permits their use. Never replace a community's preferred name with a model vendor's label without review.

The inventory uses IANA-registered language identifiers and CLDR 49 English names where available. Some three-letter tags still require authoritative or native-language name review; unknown names are explicitly marked rather than guessed. In the current Common Voice locale union, 191 of 340 entries have a resolved English display name and 149 still need name review. The inventory remains a **working research index**, not a complete inventory of the world's living languages. Continue expanding it using official language-tag/locale standards and community-reviewed names without violating source-data terms.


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

Current research candidates include multilingual Whisper, Qwen3-ASR 0.6B/1.7B, Nemotron 3.5 streaming ASR, and Meta MMS. Their coverage, runtime, and distribution terms differ substantially.

- Whisper's model card reports training data covering 98 languages, while the current official tokenizer exposes 100 language-code tokens. The catalogue records both values separately. A token is not a quality guarantee; the model card says results are uneven across languages and lower-resource languages can have lower accuracy. It also says Whisper is not real-time transcription out of the box.
- Qwen3-ASR 0.6B and 1.7B declare Apache-2.0 and claim 30 languages plus 22 Chinese dialect/variety labels, with streaming and offline inference. The 1.7B checkpoint is a larger resource option. Both still need complete runtime, device, licence, and offline-packaging assessment.
- Meta MMS claims ASR across 1,107 languages, but its model card lists CC-BY-NC-4.0, so it is blocked from Brightdesk distribution pending legal review.
- Nemotron 3.5 documents 40 language-locales with three different readiness levels; its rights review remains open.

None of these claims is a Brightdesk support guarantee.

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

The machine-readable catalogue in `data/language-coverage.json` separates language identifiers from model coverage claims. Its current state is intentionally `starter-seed-not-exhaustive`.


- OpenAI Whisper's model card reports training data for 98 non-English languages and warns that performance varies by language and training-data quantity: https://github.com/openai/whisper/blob/main/model-card.md
- Whisper's official tokenizer defines 100 language codes; the registry stores canonical BCP 47 tags and records legacy aliases separately in limitations: https://github.com/openai/whisper/blob/main/whisper/tokenizer.py
- Whisper's official README distinguishes English-only checkpoints such as `tiny.en` from multilingual checkpoints and points to the tokenizer for the available language codes: https://github.com/openai/whisper
- Qwen's official Qwen3-ASR repository states that its 0.6B and 1.7B models support 30 languages and 22 Chinese dialects, with streaming and offline inference: https://github.com/QwenLM/Qwen3-ASR
- The official Qwen3-ASR-0.6B-hf and Qwen3-ASR-1.7B-hf model cards declare Apache-2.0: https://huggingface.co/Qwen/Qwen3-ASR-0.6B-hf and https://huggingface.co/Qwen/Qwen3-ASR-1.7B-hf
- Sherpa's Nemotron 3.5 streaming documentation distinguishes 19 transcription-ready, 13 broad-coverage higher-error, and 8 adaptation-required locales: https://k2-fsa.github.io/sherpa/onnx/nemo/nemotron-streaming.html
- Meta's MMS fine-tuned ASR checkpoint reports transcription for 1,107 languages across adapters, but uses CC-BY-NC-4.0: https://huggingface.co/facebook/mms-1b-all
- Unicode CLDR 49 is the current locale-data reference used for localized names, scripts, and formatting: https://cldr.unicode.org/downloads/cldr-49
- Mozilla Common Voice Scripted Speech v27.0 and Spontaneous Speech v5.0 provide locale-level evaluation corpus statistics; release metadata is tracked separately from model claims: https://github.com/common-voice/cv-dataset

These sources establish model research directions, not Brightdesk support guarantees or automatic permission to redistribute every model. Each version, weight file, training-data basis, runtime, and target platform needs its own review.

## Research corpus inventory

The separate [speech corpus inventory](../data/speech-corpus-inventory.json) records two Mozilla Common Voice releases as development/evaluation resources, not as recognizer support:

- Scripted Speech v27.0: 295 locales, 42,592.91 total hours, and 29,295.41 validated hours.
- Spontaneous Speech v5.0: 80 locales, 541.45 total hours, and 301.99 validated hours.

The inventory contains per-locale counts so evaluation planning can identify languages with small or unvalidated samples. Some locales have little data or no validated transcription. Corpus coverage is not equal to model coverage or acceptable recognition accuracy. The inventory contains metadata only; it does not include recordings or transcripts. Use corpus media only in controlled development/evaluation after checking the release, licence, contribution consent, and handling requirements. Do not bundle corpus media or fetch it during ordinary dictation, and never use customer audio or text as an evaluation corpus.

## Identifier corrections and review notes

The locale library used for formatting can return a broader language alias for a valid, specific IANA subtag. That behaviour must not be used as the identifier key. The registry preserves `bxk` Bukusu (macrolanguage `luy`), `gya` Northwest Gbaya (macrolanguage `gba`), `kmr` Northern Kurdish (macrolanguage `ku`), and `mhr` Eastern Mari (macrolanguage `chm`) as distinct entries. The Common Voice `ipk` source locale is mapped to the IANA tag `ik` (Inupiaq), with the original dataset tag retained in the corpus record. Whisper's `tl` tokenizer code remains Tagalog and is not merged with Qwen's `fil` Filipino tag; the Whisper legacy `jw` token is recorded under its IANA preferred value `jv`.

## Automated validation

The registry is validated by `scripts/validate-language-coverage.mjs` with the committed JSON Schema. Regression tests live in `tests/language-coverage-validator.test.mjs`. Run them with Node.js 24.22.2 using `npm run validate:languages` and `npm test`.

The validator rejects duplicate language tags, dangling model references, unsupported model-coverage claims, model count mismatches, non-commercial/restricted models marked as approved, and any `verified` language entry that lacks at least two human-speaker reviewers, a lawful evaluation corpus, measured metrics and thresholds, platform results, and an independently reviewed model licence with platform verification. This is a safety gate against overstating language support, not a replacement for a language-quality evaluation.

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
