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


## CPAL 0.18.2 — draft microphone adapter dependency

**Source:** RustAudio CPAL, tag `v0.18.2`, resolved tag commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`: https://github.com/RustAudio/cpal/tree/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7

**Declared package licence:** Apache License 2.0, as declared by the tagged CPAL `Cargo.toml`.

**Status:** The direct crate is pinned in the draft audio-crate manifest. Its workspace lockfile has not yet been regenerated, and the complete resolved target-specific/transitive dependency set has not yet been admitted. This notice records only CPAL's own declared licence; it is not a completed third-party notice for CPAL's dependencies or native system libraries.

Apache License 2.0: https://www.apache.org/licenses/LICENSE-2.0
