# Model and dependency provenance register

This register separates code/runtime dependencies from speech models and datasets. A library licence does not establish rights to a model's weights or training data.

## Runtime and audio dependencies

| Item | Role | Source / exact version | Licence evidence | Decision and outstanding work |
|---|---|---|---|---|
| CPAL | Cross-platform audio capture and device access | https://github.com/RustAudio/cpal/tree/v0.18.2; release commit e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7 | Upstream release and tagged manifest; Apache-2.0 | Approved for engineering implementation. Resolve and lock every target-specific dependency; verify Windows, macOS, and Linux capture/device lifecycle; produce notices. |
| Sherpa-ONNX Rust API | On-device streaming/offline ASR | https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.4 | Wrapper and sys manifests declare Apache-2.0; the native library set and resolved dependencies require separate review | Current candidate only; not integrated or admitted. See [the v2.0.4 audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md). |
| Sherpa-ONNX native runtime archives | Native ASR runtime libraries | Version-matched v2.0.4 release assets from https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4 | Release metadata is reference evidence only; target-native library licences, independent byte hashes and redistribution obligations remain unverified | Candidate metadata only. Do not use archives in a build until downloaded through controlled intake, independently hashed, inventoried and reviewed. See [the v2.0.4 audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md). |
| Brightdesk bounded audio buffer | Bounded handoff between capture and worker threads | Internal Brightdesk-Voice feature branch feature/bounded-audio-buffer | Internal source; repository licence decision remains open | Under review. The buffer is now part of the main-branch audio pipeline. Required Rust workspace verification and target-hardware callback measurements remain outstanding; do not call it verified or real-time safe. |

### CPAL 0.18.2 evidence

- Upstream release page identifies 0.18.2 as the latest listed release, dated 16 August 2026.
- The default native backends include WASAPI on Windows, CoreAudio on macOS, and ALSA on Linux.
- Keep optional backends disabled until a documented requirement exists.
- Linux builds require the relevant ALSA development files.
- Upstream release notes: https://github.com/RustAudio/cpal/releases/tag/v0.18.2
- Exact manifest: https://github.com/RustAudio/cpal/blob/v0.18.2/Cargo.toml

### Historical Sherpa-ONNX 2.0.1 evidence (superseded)

This section is retained for the exact 2.0.1 release only. The current Rust runtime candidate is 2.0.4; see [the v2.0.4 candidate audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md).

- Upstream release v2.0.1 was published on 26 October 2026.
- The Rust wrapper and sys crate declare Apache-2.0.
- The Rust wrapper provides online/streaming and offline recognition APIs.
- The default static build downloads an OS/architecture-matched native archive from the versioned upstream GitHub release. SHERPA_ONNX_LIB_DIR and SHERPA_ONNX_ARCHIVE_DIR are provided for pre-provisioned libraries/archives.
- Build script: https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.1/sherpa-onnx/rust/sherpa-onnx-sys/build.rs
- Rust crate manifest: https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.1/sherpa-onnx/rust/sherpa-onnx/Cargo.toml
- Rust API examples: https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.1/rust-api-examples
- Release and checksum list: https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1

The complete resolved dependency set and every native release asset still need to be added to the repository's generated provenance evidence before customer release.

## Draft RVC runtime and CPU SDK

| Item | Role | Source / exact version | Licence evidence | Decision and outstanding work |
|---|---|---|---|---|
| `vocal-fast-rs` 0.4.1 | Local real-time RVC audio-to-audio runtime | https://github.com/MosRat/vocal-fast-rs/tree/5ffc3637f27af1cf74f57394a81a1096106adc48 | Exact upstream Cargo workspace declares MIT | Draft optional integration in PR #68. Runtime default/model-import feature is disabled. Confirm native feature build, full resolved dependency licences, security, offline behavior and all target builds before admission. |
| oneDNN 3.14.2 | Native CPU graph operators used by the RVC backend | https://github.com/uxlfoundation/oneDNN/tree/4db284662a37cf46401655b5ee99391d9de52c00 | Exact source LICENSE declares Apache-2.0. Standalone THREADPOOL runtime is required. | Draft CI builds exact commit with GPU off and inference-only primitive set. Verify exact feature compile, package notices, binary linkage, and cross-platform SDK distribution before release. |

No RVC model weights or shared acoustic assets are included. Source runtime licences do not clear model weight, HuBERT, RMVPE, FAISS, training-data or source-voice rights. Model-specific provenance and explicit user permission remain mandatory.
 
## Speech model candidates

| Candidate | Role | Licence / provenance evidence | Decision |
|---|---|---|---|
| Official OpenAI Whisper `tiny.en` checkpoint | Initial English offline-dictation baseline | The official OpenAI Whisper README explicitly states that code and model weights are released under MIT: https://github.com/openai/whisper. The official loader pins the `tiny.en` checkpoint URL containing SHA-256 `d3dd57d32accea0b295c96e26691aa14d8822fac7d9d27d5dc00b4ca2826dd03`: https://github.com/openai/whisper/blob/main/whisper/__init__.py | Approved as the initial prototype model source. Generate the ONNX files from this exact official checkpoint using the pinned Sherpa-ONNX v2.0.1 export script; record exporter inputs, Python build dependencies, output hashes, and MIT/Apache notices. Do not use an unverified mirror as the provenance root. This model is utterance-based, not token-streaming. Measure Australian-English accuracy and latency before selecting it for release. |

| Candidate | Role | Licence / provenance evidence | Decision |
|---|---|---|---|
| sherpa-onnx streaming Zipformer English (2023-06-26 export) | Low-latency English streaming ASR prototype | The exported Hugging Face mirror declares Apache-2.0: https://huggingface.co/csukuangfj/sherpa-onnx-streaming-zipformer-en-2023-06-26. It identifies the upstream training checkpoint as https://huggingface.co/Zengwei/icefall-asr-librispeech-streaming-zipformer-2023-05-17. An open upstream issue reports that the original checkpoint repository has no declared licence and questions whether the exported mirror can establish redistribution rights: https://github.com/k2-fsa/icefall/issues/2102 | Do not bundle or redistribute pending confirmation of the model owner's rights and training-data terms. |
| Meta MMS fine-tuned ASR ALL (MMS-1B) | Broad-coverage ASR research candidate. Model card says the checkpoint transcribes 1,107 languages and has adapters for 1,162 language training coverage. | https://huggingface.co/facebook/mms-1b-all | **Blocked pending legal review.** Model card declares CC-BY-NC-4.0. Do not bundle or redistribute until it is established that Brightdesk's intended use and distribution comply with the non-commercial restriction. One billion parameters also requires careful low-resource hardware evaluation. |
| Other ASR models | Alternative streaming or offline recognizers | Each model has its own weights, source, training-data, and use terms | Evaluate separately; no blanket approval from the runtime/library licence. |

## Multilingual model research candidates

| Candidate | Documented language capability | Evidence | Current decision |
|---|---|---|---|
| Whisper multilingual checkpoints (for example, `tiny`, `base`, `small`) | Whisper's model card describes training data spanning 98 different languages. Performance differs by language and correlates with the amount of training data. | https://github.com/openai/whisper/blob/main/model-card.md and https://github.com/openai/whisper | Evaluate as a broad-coverage baseline. The English-only `tiny.en` checkpoint is not sufficient for multilingual product coverage. Exact model rights, source hashes, accuracy and offline delivery must be checked per checkpoint. |
| Qwen3-ASR-0.6B | Qwen's official model card lists 30 languages plus 22 Chinese dialect/variety labels, with language identification and a 1.88 GB weights file. In Sherpa-ONNX 2.0.1 Rust, Qwen3 is exposed through the offline recognizer; its VAD microphone example simulates interim output by repeatedly decoding offline prefixes/segments, not through native `OnlineRecognizer` streaming. | https://github.com/QwenLM/Qwen3-ASR and https://huggingface.co/Qwen/Qwen3-ASR-0.6B | Research candidate. The model card declares Apache-2.0. Verify the immutable model revision, SHA-256 for every weight/config/tokenizer file, conversion chain, full local runtime and dependency tree, training-data information, security, device resources, and offline packaging. It is not yet integrated or platform-verified. |
| Nemotron 3.5 ASR streaming 0.6B | Documentation describes one checkpoint covering 40 language-locales: 19 transcription-ready, 13 broad-coverage with higher error rates, and 8 adaptation-ready that require fine-tuning. | https://k2-fsa.github.io/sherpa/onnx/nemo/nemotron-streaming.html | Blocked pending full licence/provenance review. Do not treat adaptation-ready or broad-coverage locales as transcription-ready. Confirm model licence, training-data rights, exact source revision, memory/runtime needs, and distribution terms. |

These model lists are examples of the available research landscape, not a limit on Brightdesk's language ambition and not guarantees of quality. Every model must be assessed separately. Maintain the language/locale inventory and test evidence in [LANGUAGE-COVERAGE.md](LANGUAGE-COVERAGE.md). The current machine-readable seed is [data/language-coverage.json](../data/language-coverage.json), validated against [schemas/language-coverage.schema.json](../schemas/language-coverage.schema.json). It is explicitly not an exhaustive world-language list.

## Excluded reference material

The archived Storytold realtime-voice-conversion project may be consulted only for high-level lessons. Its repository does not establish source reuse rights. Do not copy or fork its code, assets, models, or documentation.

## Required record for each model or package

1. Exact name, version, immutable commit or artifact identifier.
2. Canonical source and retrieval date.
3. SHA-256 hash for each source archive, binary, or model file.
4. Exact licence text, copyright notices, attribution, and redistribution obligations.
5. Model-weight licence, training-data provenance, and use restrictions, where applicable.
6. Full resolved dependency tree and notices.
7. Security review and known vulnerabilities.
8. Platform, architecture, accelerator, and toolchain compatibility.
9. Network behavior and reproducible offline build/execution evidence.
10. Artifact size, storage implications, and approved delivery channel.
11. Reviewer, decision date, conditions, and rejection rationale if applicable.

A model-card label or runtime-library licence is not a substitute for the exact upstream rights evidence. A benchmark result is meaningful only with hardware, configuration, input conditions, and measurement method.

The language catalogue uses BCP 47/IANA identifiers and Unicode CLDR data for locale names, scripts and formatting. SIL's ISO 639-3 code tables are a discovery/reference source, but their terms prohibit a product from providing a means to redistribute the code set; do not add a full raw SIL code-table archive to this repository or a Brightdesk installer without an approved compliance plan. See https://iso639-3.sil.org/code_tables/download_tables and https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry.


## Historical Sherpa-ONNX 2.0.1 runtime admission audit — 13 November 2026

The 2.0.1 runtime/native-library audit is retained as historical evidence. The 2.0.3 audit is also retained as version-specific historical evidence. Current candidate selection is recorded in the [Sherpa-ONNX 2.0.4 candidate audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md). No version is admitted to the Brightdesk workspace.

- Exact tag commit: \`af2d8d81dbfa61c4cea4c568da78f3982edca005\`.
- Wrapper/sys crates both declare Apache-2.0; complete Rust, build, ONNX Runtime and bundled-native licences/notices still need resolution.
- The build script can download native archives if the build is not given \`SHERPA_ONNX_ARCHIVE_DIR\` or \`SHERPA_ONNX_LIB_DIR\`. Brightdesk must provision and hash-check all native inputs, fail closed, and block build-time network access.
- Six shared-library archive candidates and upstream SHA-256 digests are recorded in the audit for Windows x64/ARM64, macOS x64/ARM64, and Linux x64/AArch64. These are candidate assets, not a selected linkage mode or redistribution approval.

## Historical Sherpa Rust API integration design — 13 November 2026

The pinned v2.0.1 Rust API has now been reviewed at source level. The Brightdesk adapter plan distinguishes `OnlineRecognizer` native streaming from `OfflineRecognizer` utterance recognition and Qwen's VAD-assisted simulated streaming. See [Sherpa-ONNX Rust ASR integration design](SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md). No dependency, native archive, or model binaries have been added.

## Offline ASR model evaluation — 13 November 2026

A comparative research note records the first model evaluation plan: [Offline ASR model candidate evaluation](ASR-MODEL-CANDIDATE-EVALUATION.md).

- Nemotron 3.5 streaming ASR: 40 language-locales are split into 19 transcription-ready, 13 higher-error broad-coverage, and 8 adaptation-required. Its OpenMDW-1.1 licence and all source/data/export rights must be checked.
- Qwen3-ASR: the official base model claims 30 languages and 22 Chinese dialect/variety labels and declares Apache-2.0. The Sherpa int8 export is an 878,702,423-byte archive; the release asset digest is recorded in the evaluation. Sherpa-ONNX 2.0.1 Rust currently exposes Qwen3 as offline ASR; its VAD-driven repeated offline decoding example is simulated streaming, not native online streaming. Conversion provenance and notices remain open.
- Whisper multilingual remains a comparison baseline. The existing `tiny.en` checkpoint is English-only.
- Meta MMS-1B-all remains blocked while its public checkpoint declares CC-BY-NC-4.0.

The Qwen and Nemotron packs are optional resource candidates, not installer defaults. No model binaries, third-party converter scripts, Rust dependencies, or runtime downloads were added by this documentation work.


## Language inventory and model-pack trust evidence — 13 November 2026

The [BCP 47 coverage registry](../data/language-coverage.json) currently records 363 distinct tags: 101 identifiers have model-language claims and 262 remain evaluation targets. The separate [Common Voice corpus inventory](../data/speech-corpus-inventory.json) records 340 distinct locale identifiers across scripted and spontaneous releases. Locale display labels are sourced from Unicode CLDR and IANA descriptions; they do not establish recognition capability.

The [Glottolog 5.4 full snapshot](../data/glottolog-languoid-inventory.json) contains 27,275 source languoid records. The separate [focused global discovery inventory](../data/global-language-inventory.json) is a projection of that same source containing 7,685 Spoken L1 Language and 228 Sign Language records. The two counts overlap. Neither inventory is a verified recognition-support list or an exhaustive census. See [language coverage and discovery boundaries](LANGUAGE-COVERAGE.md) and [inventory methodology](GLOBAL-LANGUAGE-INVENTORY.md).

Optional local model packs use a versioned manifest, safe relative artifact paths, byte-size and SHA-256 checks, symlink and path-escape rejection, explicit language/licence/provenance claims, and detached Ed25519 signatures checked against a trusted keyring. See [model-pack manifest policy](MODEL-PACK-MANIFEST.md). Packs remain disabled by default; no model weights or native runtime archives are included in the repository, and metadata provenance URLs are never runtime download instructions.

## Native archive verification status

The [2.0.1 archive record](../data/sherpa-onnx-2.0.1-native-archives.json) and [verifier](../scripts/verify-sherpa-native-archive.mjs) are version-specific: the script is hard-coded to Sherpa-ONNX 2.0.1 shared archives and must not be used for newer releases. The v2.0.3 and v2.0.4 audits contain version-specific release metadata, but this repository does not yet have a verified v2.0.4 archive manifest/verifier. Do not reuse the 2.0.1 verifier for 2.0.3 or 2.0.4. A release metadata digest is not a licence approval or an application inference test.
