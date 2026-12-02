# Omnilingual ASR language-candidate inventory

**Status:** research inventory only; not an approved recognizer, model pack or customer-facing support list.  
**Reviewed:** 3 December 2026.

## Why this model family matters

Meta's Omnilingual ASR project describes a multilingual speech-recognition suite covering more than 1,600 languages. It publishes multiple CTC and LLM model sizes, plus a per-language character error rate (CER) table for its 7B LLM-ASR system. The repository README and LICENSE state Apache 2.0 at project level; this is not treated as clearance for every individual source file or model artifact.

Brightdesk has recorded the model's identifiers in a separate inventory rather than copying them into the BCP 47 catalogue as if they were already canonical or verified.

## What was added

`data/omnilingual-asr-language-candidates.json` contains the pinned upstream language/script identifiers, their source code and script fields, optional suffixes, an exact ISO 639-3/Glottolog 5.4 join where a single spoken record exists, and the corresponding 7B LLM result row when present.

| Inventory measure | Count |
|---|---:|
| Upstream language/script identifiers | 1,672 |
| Distinct source language codes | 1,650 |
| Distinct source code/script pairs | 1,670 |
| Exact unique Glottolog spoken-record matches | 1,630 |
| No exact Glottolog match | 42 |
| Ambiguous Glottolog matches | 0 |
| Identifier rows without a 7B CER result | 10 |
| 7B metrics rows in the upstream CSV | 1,683 |
| 7B metrics rows absent from the language-ID list | 21 |

These counts measure source identifiers and research records. They are not 1,672 distinct human languages or 1,672 Brightdesk-supported languages. Multiple identifiers can be different scripts or source variants for one language. Some codes have no exact Glottolog record in the current source join.

## Quality results are model-specific

The included training-hours and CER values are from the upstream **7B LLM-ASR** table. They do not describe the smaller 300M CTC model, a streaming recognizer, or Brightdesk's eventual integrated system. Missing and extra rows are retained; they are not guessed or silently reconciled. Character error rate is not constrained to 100 percent: insertions can make the number of errors exceed the reference-character count. The inventory preserves the source percentages rather than clipping or normalising them.

Meta's current README states that its 7B LLM-ASR has CER below 10 for 78% of the 1,600+ language set. That is an upstream headline, not a universal promise of quality. The individual rows show significant variation and must be interpreted by language and test conditions.

## First practical candidate: 300M CTC int8

Sherpa-ONNX documents an Omnilingual 300M CTC int8 model package. Its documented `model.int8.onnx` file is approximately 348 MB. The model is an attractive first **offline phrase/utterance** candidate to benchmark because it is far smaller than the published 6.1 GiB FP32 300M LLM checkpoint or 30 GiB 7B LLM variant.

This is not yet a Brightdesk-approved model pack. Before admission, the team must verify exact file hashes, conversion provenance, licenses/notices for every artifact, storage and RAM use, CPU-only speed, latency, accuracy and behavior on supported Windows, macOS and Linux hardware. The current Sherpa documentation lists CTC models; it does not establish that this candidate is a finished low-latency streaming dictation model. Keep streaming recognition as a separate evaluation track.

No model weights, native runtime archives, test audio or remote download code were added by this change.

## BCP 47 mapping is deliberately not guessed

The source identifiers look like `eng_Latn`, `cmn_Hans`, or `tgl_Latn`. They are source language/script identifiers, not guaranteed canonical BCP 47 tags. Blindly rewriting the underscore as a hyphen or running every code through a locale alias library can collapse a specific language into a broader macrolanguage or substitute a different language identifier.

Every mapping must be checked against the current IANA Language Subtag Registry and Unicode CLDR data, while preserving the exact language identity, script and any meaningful regional/variant information. The current inventory therefore leaves `bcp47_tag` as `null` and keeps every candidate ineligible for first-install auto-selection.

The IANA Language Subtag Registry directory currently lists a `language-subtag-registry` file modified 19 November 2026. Use that current registry as the starting point for a separately versioned mapping pass; do not use the older date in the existing catalogue as proof it is still the latest source.

## Reproducible regeneration

The generator `scripts/build-omnilingual-asr-language-candidates.mjs` accepts local copies of:
- `src/omnilingual_asr/models/wav2vec2_llama/lang_ids.py` from the pinned Meta commit;
- `per_language_results_table_7B_llm_asr.csv` from the same pinned commit;
- the checked-in Brightdesk Glottolog 5.4 `data/global-language-inventory.json`.

Before writing output, it verifies the two upstream Git blob SHA-1 values against the pinned source metadata. It does not access the network. An engineer must obtain the source files separately, verify their provenance, and pass their local paths to the generator. The output is data only and does not download or install a model.

## Sources

- Meta, [Omnilingual ASR repository](https://github.com/facebookresearch/omnilingual-asr), pinned commit `81f51e224ce9e74b02cc2a3eaf21b2d91d743455`.
- [Pinned per-language 7B LLM-ASR results](https://github.com/facebookresearch/omnilingual-asr/blob/81f51e224ce9e74b02cc2a3eaf21b2d91d743455/per_language_results_table_7B_llm_asr.csv).
- Sherpa-ONNX, [Omnilingual ASR models](https://k2-fsa.github.io/sherpa/onnx/omnilingual-asr/models.html).
- IANA, [Language Subtag Registry directory](https://ftp.iana.org/assignments/language-subtag-registry/).
- Glottolog 5.4 attribution and source scope, as recorded in [Global language inventory methodology](GLOBAL-LANGUAGE-INVENTORY.md).

## Admission gates before first-install use

- [ ] IANA/CLDR BCP 47 mapping reviewed and tested without language/macrolanguage collapse.
- [ ] Exact model version, runtime version, converted artifacts, provenance and SHA-256 manifest approved.
- [ ] Model weights, tokenizer, conversion code, native dependencies and all notices independently reviewed for redistribution.
- [ ] CPU-only benchmarks on representative hardware for Windows, macOS and Linux.
- [ ] Language-by-language evaluation, with native/fluent speaker review and explicit limitations.
- [ ] Offline signed Brightdesk-controlled package delivery and rollback test.
- [ ] Distinction between offline phrase recognition and live streaming is visible in product capability metadata.

Until these gates pass, no Omnilingual candidate may be automatically selected or downloaded during first-time product installation.


## Licence reconciliation gate

The pinned language-ID source file `src/omnilingual_asr/models/wav2vec2_llama/lang_ids.py` has a BSD-style notice in its file header, while the upstream repository README and top-level LICENSE state Apache-2.0. The file's exact Git blob is pinned in this inventory, but a content hash proves source identity only; it does not resolve which licence governs the file or grant redistribution rights.

The inventory records `source.license_review_status = requires-reconciliation` and preserves the conflict in `source.license_review_note`. Do not treat the project-level Apache-2.0 field as a legal conclusion for the language-ID file. Obtain authoritative upstream clarification or a documented rights analysis before redistributing source-derived material where the notice matters. Independently review every model checkpoint, tokenizer, vocabulary, conversion tool, native runtime and bundled artifact; none is approved by this inventory.
