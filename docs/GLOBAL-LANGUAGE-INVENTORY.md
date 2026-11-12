# Global language discovery inventory

**Status:** source-attributed reference data; not a recognition-support register.

## Purpose

The existing `data/language-coverage.json` registry records language tags, model claims, and evidence for recognition quality. It is deliberately separate from this discovery inventory. The two files answer different questions:

- **Global discovery inventory:** which source-classified language records should Brightdesk consider when expanding language research?
- **Recognition coverage registry:** which language/model/platform combinations have evidence, and what level of dictation support is actually verified?

Do not infer BCP 47 tags from Glottocodes or ISO 639-3 codes. Do not infer speech-recognition support from a language appearing in this inventory.

The companion [`data/glottolog-languoid-inventory.json`](../data/glottolog-languoid-inventory.json) contains the full 27,275-record Glottolog languoid taxonomy, including family, language and dialect levels. It contains the same 7,913 Spoken L1 Language and Sign Language records represented by this focused projection, so those counts overlap. Use the full snapshot for broad taxonomy discovery and this focused inventory for the additional fields and category-specific workflow documented here.

## Source and method

This dataset is derived from the official [Glottolog 5.4 CLDF release](https://github.com/glottolog/glottolog-cldf/releases/tag/v5.4), published 10 November 2026.

Citation: Hammarström, Harald & Forkel, Robert & Haspelmath, Martin & Bank, Sebastian. 2026. *Glottolog 5.4*. Leipzig: Max Planck Institute for Evolutionary Anthropology.

- DOI: https://doi.org/10.5281/zenodo.24101243
- Dataset licence: [Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/)
- Language table: `cldf/languages.csv`, Git blob `ae726f85d573b462c0ab95d9c83c63f3e8faa17a`
- Category/value table: `cldf/values.csv`, Git blob `ac9258f5371765310f44bcb883f99bbf3cfe3508`

The focused builder joins `values.csv::Language_ID` to `languages.csv::Glottocode`, selecting only Glottolog's `category-Spoken_L1_Language` and `category-Sign_Language` classifications. Family, dialect, pseudo-language, and other category records are not treated as separate spoken-L1 or signed-language records here. The companion full snapshot retains all 27,275 languoids, including those family and dialect records. Source endangerment classifications are retained separately.

## Current source-derived counts

| Measure | Count |
|---|---:|
| Spoken L1 language records | 7,685 |
| Sign-language records | 228 |
| Total discovery records | 7,913 |
| Spoken records without an ISO 639-3 code in this source | 485 |
| Sign-language records without an ISO 639-3 code in this source | 71 |

The spoken L1 category includes 972 records Glottolog classifies as extinct and 11 without an endangerment classification. The signed-language category includes 3 records classified as extinct and 52 without an endangerment classification. See `counts.endangerment_status` for the complete breakdown.

## Companion full languoid snapshot

The broader `data/glottolog-languoid-inventory.json` manifest and its 14 numbered shards retain all 27,275 Glottolog 5.4 languoids: 13,773 dialect-level records, 8,623 language-level records, and 4,879 family-level records. This includes the same 7,913 Spoken L1 Language and Sign Language category records selected by the focused projection. These datasets overlap; their counts are not additive. The full snapshot has its own strict schema and developer-only importer, with both source Git blob hashes pinned and CC BY 4.0 attribution retained.

The full snapshot supports broader taxonomy discovery; this document continues to describe the 7,913-record focused projection and its additional source metadata.

## Important boundaries

- This is not an exhaustive inventory of every language, variety, dialect, or sign language in the world.
- Glottolog's classifications and endangerment assessments remain attributed to Glottolog; they are not Brightdesk support or quality assessments.
- Glottocodes are the primary identifiers. ISO 639-3 is included only where the source supplies it; missing values remain `null`.
- No BCP 47 language tags are fabricated from Glottocodes or ISO codes.
- Signed languages are a separate modality. They are not microphone dictation and require their own visual-language architecture, privacy/consent design, and human evaluation.
- Inventory presence does not mean a local model exists, has acceptable quality, is legally redistributable, or has been tested on Windows, macOS, or Linux.
- The dataset contains metadata only: no audio, recordings, transcripts, or customer content.

## Rebuilding the inventory

Use the exact tagged CSV files. The build script verifies their Git blob SHA-1 values before producing the JSON.

```sh
curl --fail --location --output /tmp/glottolog-languages.csv \
  https://raw.githubusercontent.com/glottolog/glottolog-cldf/v5.4/cldf/languages.csv
curl --fail --location --output /tmp/glottolog-values.csv \
  https://raw.githubusercontent.com/glottolog/glottolog-cldf/v5.4/cldf/values.csv

npm run build:global-language-inventory -- \
  --languages /tmp/glottolog-languages.csv \
  --values /tmp/glottolog-values.csv \
  --output data/global-language-inventory.json
```

This is repository-maintenance work. Customer software must not fetch Glottolog or update this inventory at runtime. Review source changes, updated counts, attribution, and licence obligations before changing the pinned release or hashes.

## Files

- Data: [`data/global-language-inventory.json`](../data/global-language-inventory.json)
- Schema: [`schemas/global-language-inventory.schema.json`](../schemas/global-language-inventory.schema.json)
- Builder: [`scripts/build-global-language-inventory.mjs`](../scripts/build-global-language-inventory.mjs)
- Tests: [`tests/global-language-inventory.test.mjs`](../tests/global-language-inventory.test.mjs)
