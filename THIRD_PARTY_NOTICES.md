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


## Storytold realtime-voice-conversion — reference only

**Source:** https://github.com/storytold/realtime-voice-conversion  
**Status at review:** archived by its owner on 10 October 2026. The reviewed
repository root contains no licence file or licence declaration.

Brightdesk-Voice uses this repository only as a high-level engineering
reference. No source code, CycleGAN implementation, model weights, training
data, audio assets, protocol definition files, generated files or dependencies
from that project have been copied or redistributed in Brightdesk-Voice.

The Brightdesk-Voice MIT licence applies only to original Brightdesk-authored
work within the scope defined in [LICENSE-SCOPE.md](LICENSE-SCOPE.md). It does not grant, replace or imply a licence for
any material in the Storytold repository. Do not copy, adapt or redistribute
that project's material unless its rights holder provides clear permission
covering the exact material and intended use.
