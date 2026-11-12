# ADR 0002: Build multilingual dictation around language standards and multiple ASR models

- **Status:** Accepted
- **Date:** 2026-11-12
- **Scope:** Shared Brightdesk-Voice engine and the ten approved Brightdesk product adapters

## Context

The owner requires Brightdesk dictation to cover the widest practical range of the world's spoken languages, not only English or a small set of major commercial languages. Coverage must include regional variants, lower-resource and Indigenous languages, multiple scripts, right-to-left writing, and code-switching where the selected model genuinely supports it.

No single model is a safe assumption for all languages. Model language counts are not equivalent to verified locale coverage or recognition quality. Models differ in accuracy, latency, memory requirements, supported scripts, training data, and licensing.

## Decision

1. Use canonical **IETF BCP 47** language tags for engine APIs, user preferences, and transcript metadata. Resolve aliases using the IANA Language Subtag Registry.
2. Use **Unicode CLDR** for localized language/script names, script and writing-direction metadata, locale formatting, likely subtags, and aliases.
3. Use ISO 639-3 as a discovery/reference system for individual languages, while respecting SIL's terms. Do not mirror raw SIL code tables or enable users to redistribute the code set unless a specific compliant distribution design is approved.
4. Maintain a versioned, machine-readable language/model catalogue. Each language, locale, dialect/variety, recognition mode, platform, and model gets its own evidence and status. The current starter catalogue is not exhaustive.
5. Use a provider-neutral ASR interface so multiple model families and language packs can coexist. The engine must not hard-code one model, language list, script, or locale.
6. Keep explicit user language selection authoritative. Automatic language identification must expose confidence and uncertainty, and must not silently override a user selection.
7. Evaluate broad-coverage and language-specific models in parallel. A model's published language list creates an experimental claim only; native/fluent-speaker testing is required before a language is marked verified.
8. Preserve native scripts, right-to-left text, diacritics, combining marks, and locale-specific punctuation/formatting. Do not silently translate or transliterate speech.
9. Keep sign-language research separate from microphone-based ASR because sign languages require visual input, camera consent/privacy controls, and their own dataset rights and human evaluation.

## Model evidence recorded at acceptance

- **Whisper multilingual:** the model card describes multilingual ASR trained across 98 languages. Quality varies by language. The English-only `tiny.en` model remains a baseline, not the multilingual solution.
- **Qwen3-ASR-0.6B:** the official model card declares Apache-2.0, reports 30 languages plus 22 Chinese dialect/variety labels, supports streaming and offline inference, and lists a 1.88 GB weights file. This is a promising research candidate, but local runtime integration, memory use, and every claimed locale remain unverified.
- **Meta MMS-1B-all:** the model card claims ASR across 1,107 languages, but declares CC-BY-NC-4.0. This model is blocked pending legal review and is not approved for Brightdesk bundling or distribution.
- **Nemotron 3.5 streaming ASR:** the documentation describes 40 language-locales split into 19 transcription-ready, 13 broad-coverage higher-error, and 8 adaptation-required locales. Licensing and full provenance remain open.

## Options considered

### One English model plus later add-ons

Rejected. This would bake English assumptions into the engine and make multilingual coverage a permanent retrofit.

### One very large multilingual model

Rejected as the only strategy. A single model may be broad but can be unsuitable for low-resource hardware, and language coverage/accuracy varies. It may also have licence or training-data restrictions.

### Multiple models behind one stable API

Accepted. This allows broad multilingual baselines, low-latency streaming models, and language-specific models to coexist. It adds catalogue, model-selection, packaging, and resource-management complexity, but avoids making one model's limitations a product-wide limit.

## Consequences

### Positive

- Language identity and locale formatting are independent of a specific recognizer.
- New models and under-served languages can be added without changing each product's integration contract.
- Model language claims, rights, and verified support remain clearly distinguishable.
- The engine can select different model sizes based on language need and available hardware.
- Offline language resources can be managed through Brightdesk-controlled distribution.

### Costs and risks

- More than one runtime or model format may eventually be needed.
- Model files can be large and increase installer/resource-storage requirements.
- Each model requires a separate legal, security, integrity, performance, and platform review.
- Lower-resource language quality may remain weak until suitable models and lawful evaluation data exist.
- Language identification and code-switching can be wrong; user override and correction are required.

## Security, privacy, and rights

- All transcription remains local and offline once approved resources are installed.
- No audio, transcript, document text, or language selection is uploaded.
- No third-party runtime model downloads; model packs must use the Brightdesk-controlled resource process.
- Model weights and training-data rights are separate from the inference library's source-code licence.
- Evaluation recordings require lawful provenance and participant consent. Speech content must not be written to application logs.
- A candidate with non-commercial restrictions is not automatically suitable simply because Brightdesk products are free.

## Verification and follow-up

- [ ] Expand `data/language-coverage.json` from its starter seed into a reviewed inventory of living spoken languages and varieties.
- [ ] Validate the catalogue against `schemas/language-coverage.schema.json` in CI.
- [ ] Pin and evaluate multilingual Whisper and Qwen3-ASR checkpoints.
- [ ] Resolve model/runtime integration and packaging without runtime network downloads.
- [ ] Decide whether Nemotron 3.5 has suitable model and training-data rights.
- [ ] Keep MMS blocked unless legal review explicitly approves its CC-BY-NC terms.
- [ ] Test language selection, language detection uncertainty, RTL text, diacritics, punctuation, code-switching, and native-script output.
- [ ] Recruit native/fluent-speaker evaluation for each language/locale before marking it verified.
- [ ] Maintain an active gap list for Indigenous and lower-resource languages.

## References

- IANA Language Subtag Registry: https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry
- Unicode CLDR 49: https://cldr.unicode.org/downloads/cldr-49
- ISO 639-3 code tables and terms: https://iso639-3.sil.org/code_tables/download_tables
- Qwen3-ASR: https://github.com/QwenLM/Qwen3-ASR
- Qwen3-ASR-0.6B model card: https://huggingface.co/Qwen/Qwen3-ASR-0.6B
- Meta MMS-1B-all: https://huggingface.co/facebook/mms-1b-all
- Nemotron 3.5 streaming ASR: https://k2-fsa.github.io/sherpa/onnx/nemo/nemotron-streaming.html
- Whisper model card: https://github.com/openai/whisper/blob/main/model-card.md
