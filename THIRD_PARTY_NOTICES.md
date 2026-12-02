# Third-party notices

This file records third-party material used in Brightdesk-Voice source and engineering data. It does not grant any rights beyond the applicable third-party licences.

## Glottolog 5.4 language discovery metadata

The file `data/global-language-inventory.json` is an adapted, source-derived discovery inventory created from selected classifications in the Glottolog 5.4 CLDF dataset. The companion `data/glottolog-languoid-inventory.json` and its numbered shards retain the complete 27,275-record Glottolog languoid taxonomy from the same release; it includes the focused inventory's selected records, so the dataset counts overlap. Both products of the source use the same attribution and CC BY 4.0 terms described below.

**Attribution**

Hammarström, Harald & Forkel, Robert & Haspelmath, Martin & Bank, Sebastian. 2026. *Glottolog 5.4*. Leipzig: Max Planck Institute for Evolutionary Anthropology. Available at https://glottolog.org/ and https://github.com/glottolog/glottolog-cldf/releases/tag/v5.4. DOI: https://doi.org/10.5281/zenodo.24101243.

**Licence**

Creative Commons Attribution 4.0 International (CC BY 4.0): https://creativecommons.org/licenses/by/4.0/

**Changes made by Brightdesk**

- Selected Glottolog languoids classified as `Spoken L1 Language` or `Sign Language`.
- Joined the category records to the CLDF language table by Glottocode.
- Excluded family, dialect, pseudo-language, and other category records from this discovery inventory.
- Converted the selected metadata to JSON, preserved missing ISO 639-3 values as null, separated spoken and signed modalities, and retained source endangerment classifications.
- Did not infer BCP 47 tags or speech-recognition support.

The adapted inventory is reference metadata only. It does not imply that Brightdesk supports any listed language, and it is not a complete inventory of every language or variety. See [Global language discovery inventory](docs/GLOBAL-LANGUAGE-INVENTORY.md) for source hashes, method, counts, and limitations.

No Glottolog recordings, audio, transcripts, or customer data are included.


## Meta Omnilingual ASR language identifiers and evaluation metadata

The file `data/omnilingual-asr-language-candidates.json` is an adaptation of language/script identifier strings and per-language 7B LLM-ASR evaluation metadata from Meta's Omnilingual ASR repository.

**Attribution**

Meta Platforms, Inc. and affiliates. *Omnilingual ASR: Open-Source Multilingual Speech Recognition for 1600+ Languages*. Repository: https://github.com/facebookresearch/omnilingual-asr. Pinned source commit: `81f51e224ce9e74b02cc2a3eaf21b2d91d743455`. See the repository's `LICENSE` file and project documentation for the Apache License, Version 2.0: https://www.apache.org/licenses/LICENSE-2.0.

**Source files and hashes**

- `src/omnilingual_asr/models/wav2vec2_llama/lang_ids.py` — Git blob SHA-1 `6a3d08684e543c5eab52a12f144d8c2234b10807`.
- `per_language_results_table_7B_llm_asr.csv` — Git blob SHA-1 `a555135c8736a3770d51c8b82a2b9b44529d89aa`.

**Changes made by Brightdesk**

- Extracted 1,672 language/script identifiers from the pinned upstream list.
- Preserved the exact source language code, script code and source-specific suffix.
- Joined a name and source metadata only where exactly one Glottolog 5.4 Spoken L1 record matched the upstream ISO 639-3 code.
- Added the corresponding 7B LLM-ASR training-hours and character-error-rate row when present; retained missing and unmatched CSV rows as count discrepancies.
- Did not infer or assign BCP 47 tags, claim Brightdesk recognition support, include model weights, or enable first-install auto-selection.

The 7B model metrics are upstream research data, not guarantees for other model sizes or Brightdesk recognition quality. Source-language identifiers are not canonical BCP 47 tags. The adapted inventory is not a customer-facing support list. No audio, speech recordings, model weights or customer content are included.


**Open source-file notice review**

The pinned `lang_ids.py` file carries a BSD-style notice in its own header, whereas the repository-level README and LICENSE state Apache-2.0. The repository-level statement is recorded as upstream project metadata only; it does not resolve the scope of the file-level notice. Brightdesk has marked this source review as `requires-reconciliation`. Do not infer redistribution permission for that file or for any model weights from the repository-level label alone. Obtain authoritative clarification and review each model/runtime artifact separately before redistribution.
