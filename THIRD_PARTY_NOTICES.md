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


## Mozilla Common Voice corpus inventory metadata

**Repository file:** `data/speech-corpus-inventory.json`  
**Sources:** Mozilla Common Voice Scripted Speech v27.0 and Spontaneous Speech v5.0 dataset listings and their published locale metadata.  
**Dataset licence:** Creative Commons CC0 1.0 Universal (CC0-1.0).  
**Official sources:** https://commonvoice.mozilla.org/lss/datasets and https://common-voice.github.io/common-voice-docs/en/datasets/

The Brightdesk file is a research-only inventory of corpus identifiers, locale
names, and published aggregate metadata. It contains no Common Voice audio,
recordings, clip-level transcripts, or speaker data. The Common Voice dataset
licence and the separate source-code licence of the `cv-dataset` repository
must not be conflated. Any future use of corpus media requires a separate
rights, consent, and privacy review.

## Unicode Common Locale Data & Rules (CLDR) 49

**Used in:** language and speech-corpus catalogue display-name and locale metadata sourced from Unicode CLDR 49.  
**Licence:** Unicode License v3 (SPDX: `Unicode-3.0`).  
**Sources:** https://unicode.org/Public/cldr/49/ and https://www.unicode.org/license.txt

Copyright © 1991-2026 Unicode, Inc. The Unicode License v3 applies to the
CLDR data files identified above. The official copyright and permission
notice is published at https://www.unicode.org/license.txt and must accompany
copies or associated documentation for the covered Unicode data. Unicode
names and marks are not Brightdesk branding.

## IANA Language Subtag Registry

**Used in:** BCP 47 language-tag identifiers and selected registry descriptions in the language catalogue.  
**Source:** https://www.iana.org/assignments/language-subtag-registry  
**Licence:** CC0 1.0 dedication for IANA/IETF protocol registry data, as described at https://www.iana.org/help/licensing-terms and linked from https://www.iana.org/protocols.

The IANA/IETF licensing statement identifies the protocol registries as
available for use and dedicates applicable rights they own under CC0 1.0.
Brightdesk uses registry identifiers and selected factual descriptions; it
does not claim ownership of the registry. RFC 5646 defines the language-tag
registry format and reference framework.

## Local RVC CPU runtime and oneDNN SDK — draft PR #68

**Runtime source:** [MosRat/vocal-fast-rs](https://github.com/MosRat/vocal-fast-rs/tree/5ffc3637f27af1cf74f57394a81a1096106adc48), version 0.4.1, exact commit `5ffc3637f27af1cf74f57394a81a1096106adc48`.

**Declared source licence:** MIT, as declared in the exact upstream Cargo workspace manifest. Brightdesk consumes the pinned Rust crates as optional Git dependencies; no upstream desktop application, product branding, model weights or application assets are copied.

**Native CPU SDK:** [oneDNN](https://github.com/uxlfoundation/oneDNN/tree/4db284662a37cf46401655b5ee99391d9de52c00), version 3.14.2, exact commit `4db284662a37cf46401655b5ee99391d9de52c00`. The exact upstream [LICENSE](https://github.com/uxlfoundation/oneDNN/blob/4db284662a37cf46401655b5ee99391d9de52c00/LICENSE) declares Apache-2.0. The optional CPU build requires the standalone THREADPOOL configuration; a generic OpenMP oneDNN package is incompatible. The draft CI builds this pinned source with GPU support disabled and inference primitives selected.

**Status:** Engineering integration only. The oneDNN SDK and RVC runtime have not yet passed the complete Brightdesk feature build. All model weights, HuBERT/RMVPE assets, FAISS indexes, source voices and training data remain outside this repository and require separate provenance and rights review. Review the generated lockfile and the full resolved dependency tree, notices, native ABI, and platform-specific redistribution obligations before release. Neither the upstream runtime MIT licence nor oneDNN Apache-2.0 grants rights to any voice model or source voice.

Apache License 2.0: https://www.apache.org/licenses/LICENSE-2.0

MIT License: https://opensource.org/license/mit/

## Runtime dependencies and model resources

The current `main` baseline has no third-party Rust runtime dependency.
The CPAL 0.18.2 integration branch adds the exact CPAL crate pin and a
Cargo-generated lockfile, with the direct CPAL Apache-2.0 notice recorded
below. This does not complete the licence review for CPAL's transitive,
target-specific or native system dependencies; each still needs review before
dependency admission and redistribution. Sherpa-ONNX remains a candidate,
not an integrated recognizer runtime. No speech-model weights or native
Sherpa-ONNX libraries are committed. Model-weight licences and training-data
rights remain separate from runtime-library licences.

The Storytold realtime-voice-conversion repository remains reference-only as
described above; no unlicensed material from it is included.


## CPAL 0.18.2 — microphone adapter dependency

**Source:** RustAudio CPAL, tag `v0.18.2`, resolved tag commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`: https://github.com/RustAudio/cpal/tree/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7

**Declared package licence:** Apache License 2.0, as declared by the tagged CPAL `Cargo.toml`.

**Status:** The direct crate is pinned and the native-host CI baseline generated a Cargo.lock with Cargo 1.100.1. This notice records only CPAL's own declared licence; it is not a completed third-party notice for CPAL's target-specific/transitive dependencies or native system libraries. Those remain separate admission gates.

Apache License 2.0: https://www.apache.org/licenses/LICENSE-2.0


## Rust native-host JSON protocol dependency

**Package:** `serde_json 1.0.157`  
**Source:** https://crates.io/crates/serde_json/1.0.157  
**Declared licence:** MIT OR Apache-2.0.  
**Use:** JSON parsing and serialization for the isolated `native-host` executable's bounded V1 JSON-lines protocol.

The native-host manifest pins `serde_json = 1.0.157`. GitHub-hosted CI on commit `e2975ce6b9526ac3eddd005e15f112a14cbd1fbd` generated an 859-line Cargo.lock and metadata for 91 packages: the three Brightdesk workspace packages and 88 registry packages. Every package in that metadata snapshot had a non-empty declared licence expression. Expressions include MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, Unlicense and Unicode-3.0 combinations.

This is only a declared-metadata inventory. The generated lockfile is available in CI artifact 17267063841 but has not yet been committed to the repository. Source-level licence text, copyright/notice obligations, vulnerabilities, target-specific native libraries and system-library redistribution requirements still require review. In particular, the Linux build used system ALSA development headers; Linux runtime packaging and macOS/Windows audio frameworks must be assessed separately. Do not treat this metadata snapshot as completed legal/security approval or package the native host for customers yet. See [native-host CI and dependency evidence](docs/NATIVE-HOST-CI-VERIFICATION.md) and [the native-host protocol implementation](native-host/README.md).

## Native host packaging

Brightdesk Voice provides `scripts/prepare-native-host.cjs` for product `beforePack` hooks. It builds the native host with the pinned `rvc-cpu` feature, provisions oneDNN from the exact v3.14.2 source commit using THREADPOOL/GPU NONE, stages the matching dynamic library beside the host, and writes a SHA-256 manifest. This is build-time compilation only; no runtime network or model download is enabled. Product installers must include the complete staged `release/voice-runtime` directory as `resources/native-host` and retain `LICENSE-ONEDNN.txt`. The SDK's exact upstream Apache-2.0 licence is included in `licenses/ONEDNN-LICENSE.txt`.
