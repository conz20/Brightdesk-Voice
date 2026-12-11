# Offline ASR model candidate evaluation

**Review date:** 13 November 2026  
**Purpose:** choose a small number of lawful, practical models for prototype testing while keeping the engine open to the world's spoken languages.  
**Status:** research findings only. No model weights or model pack are approved for Brightdesk distribution by this document.

**Runtime version note (11 December 2026):** version-specific API notes in the historical section below refer to Sherpa-ONNX 2.0.1 and are not a compatibility guarantee for newer releases. Sherpa-ONNX 2.0.4 is the current Rust runtime candidate; see the [2.0.4 source/native-archive audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md) and [2.0.4 Rust integration design](SHERPA-ONNX-2.0.4-RUST-ASR-INTEGRATION-DESIGN.md). This runtime update does not approve any model weights, model pack, language, or installer inclusion.

## Decision direction

Use one Brightdesk-owned, provider-neutral interface with multiple local model packs. No single candidate currently satisfies the global language requirement, and a model's published language count is not evidence of usable accuracy for every language, dialect, accent, or locale.

The best next prototype comparison is:

1. **Nemotron 3.5 streaming ASR** for a streaming-first path and partial results.
2. **Qwen3-ASR-0.6B int8** for a broader multilingual/offline path.
3. **Whisper multilingual** as an established comparison baseline; retain the existing official \`tiny.en\` checkpoint only as an English baseline.

This is an evaluation order, not a production selection. Keep model packs optional and installable through a future Brightdesk-controlled resource process. Do not add a model to every Suite/product installer by default.

## Candidate comparison

| Candidate | Published language information | Recognition mode | Rights and provenance snapshot | Size / practical note | Current decision |
|---|---|---|---|---|---|
| NVIDIA Nemotron 3.5 ASR Streaming 0.6B | Sherpa documentation separates 40 language-locales into 19 transcription-ready, 13 broad-coverage/higher-error, and 8 adaptation-required. | Streaming; the Sherpa export describes chunk sizes of 80, 160, 560, and 1,120 ms. | Model card declares OpenMDW-1.1. Retain the licence and origin/copyright notices. Training data, source checkpoint and export chain still require separate provenance and redistribution review. | Sherpa int8 560 ms model archive: 475,271,763 bytes (about 453 MiB). | **First streaming candidate to evaluate.** Do not count the 13 higher-error locales as verified; do not count the 8 adaptation-required locales as ready. |
| Qwen3-ASR-0.6B | Official Qwen material claims 30 languages plus 22 Chinese dialect/variety labels; the Sherpa export provides a local runtime package. | The pinned Sherpa-ONNX 2.0.1 Rust API exposes Qwen3 through `OfflineRecognizer`. Its VAD microphone example simulates streaming by repeatedly decoding offline prefixes/segments; it is not a native `OnlineRecognizer` model path. | Official base model card declares Apache-2.0. The Sherpa export is a separate artifact; its conversion provenance and all notices still need verification. The referenced third-party conversion repository does not currently expose a licence file, so do not vendor or execute its scripts without further review. | Sherpa int8 archive: 878,702,423 bytes (about 838 MiB). Weight files are optional resources, not default installer contents. | **First broader multilingual candidate to evaluate**, alongside Nemotron. Not yet a Brightdesk-supported language list. |
| OpenAI Whisper multilingual | Official model card reports 98 languages in the non-English training portion and warns that quality varies substantially by language and training-data volume. | Primarily utterance/offline. The project says near-real-time behaviour needs additional application work; it is not a native streaming token interface. | The existing official \`tiny.en\` checkpoint is the English-only baseline approved for the first prototype. Every multilingual checkpoint/export needs its own immutable source, hash, exact licence, conversion-tool and notice record. | Multiple model sizes are available; assess memory, latency and quality rather than assuming the largest model is best. | **Benchmark baseline**, not the only model and not a solution for live partial dictation by itself. |
| Meta MMS-1B-all | Model card claims broad ASR coverage across 1,107 languages; related training/adapters have still broader language counts. | Offline recognition. | The published model card declares CC-BY-NC-4.0. Its non-commercial restriction is not accepted for Brightdesk distribution. | Large 1B-parameter family and many language adapters; hardware and per-language quality also need assessment. | **Blocked. Do not bundle or redistribute.** A high language count does not override the licence. |
| NVIDIA Nemotron adaptation-ready locales | Eight of the 40 listed language-locales require adaptation/fine-tuning. | Streaming only after a valid adapted checkpoint exists. | Any adaptation must separately clear dataset licences, consent, speaker rights, model terms, and redistribution. | This is additional training work, not a ready-to-use model pack. | **Gap programme only** until a lawful, evaluated adapted model exists. |

## Immutable model-pack evidence currently available

These are release assets published by the Sherpa-ONNX \`asr-models\` release. The SHA-256 values are the release API's published asset digests; Brightdesk must independently hash each downloaded file before storing or distributing it.

| Pack | Exact asset | Size (bytes) | Published SHA-256 |
|---|---|---:|---|
| Qwen3-ASR-0.6B int8 | \`sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25.tar.bz2\` | 878,702,423 | \`393f8a14e2f5fb96746aaab342997a40641001fbd5bf9592a080a8329178ee96\` |
| Nemotron 3.5 streaming 0.6B int8, 560 ms | \`sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11.tar.bz2\` | 475,271,763 | \`c6bf5e0df765f9d5b43bc9e0536d4b4b3e7d40bdf5ecf13e45f134c51c05ae3a\` |

Source release: https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models

These digests identify the hosted archive bytes. They do not prove the training-data rights, the licence of every file inside, the accuracy of the model, or permission to redistribute every converted artifact.

## Licensing and source decisions

### Qwen3-ASR

- The official Qwen3-ASR repository and Qwen3-ASR-0.6B model card declare Apache-2.0 for the base model source/checkpoint.
- The official model claims 30 languages and 22 Chinese dialect/variety labels; treat these as research claims until native/fluent-speaker evaluation has been completed.
- Sherpa publishes an int8 conversion as a release asset. The Sherpa documentation points to a third-party conversion repository whose current GitHub metadata has no declared licence and whose default branch does not expose a \`LICENSE\` file.
- Do not assume the base model's Apache licence automatically clears the converter code, every export file, tokenizers, training material, or all redistribution packaging. Record the immutable upstream model revision, conversion source, scripts/toolchain, input and output hashes, and all notices before admitting the pack.

### Nemotron 3.5 ASR

- The model card declares NVIDIA's OpenMDW-1.1 licence. The OpenMDW FAQ describes broad use and redistribution rights subject to preserving the licence and origin/copyright notices.
- OpenMDW-1.1 has not yet been assigned an SPDX identifier in the FAQ; retain the exact licence file and use a clearly labelled local licence reference in the Brightdesk notice system until its SPDX status is resolved.
- The FAQ does not clear third-party rights in training datasets, source recordings, or other components. Verify the model card's dataset/source references and the contents of the Sherpa export independently.

### Whisper

- Keep the official \`tiny.en\` checkpoint as a clearly labelled English-only baseline.
- Do not confuse the \`tiny.en\` checkpoint with the multilingual \`tiny\` checkpoint.
- For each multilingual checkpoint, record the exact official source URL, immutable revision and hash, conversion recipe and outputs, model/code licence, and any separate dependency notices.
- The model card reports uneven performance, especially where training data is limited. Published language presence is not a Brightdesk support guarantee.

### MMS

- Keep Meta MMS out of Brightdesk model packs while the public checkpoint is marked CC-BY-NC-4.0.
- Do not include it in an installer, resource catalogue marked installable, or redistribution workflow on the basis of its broad language count.

## Historical Sherpa-ONNX 2.0.1 Rust API clarification

This section records exact v2.0.1 source observations and is not a v2.0.4 API compatibility guarantee. Current v2.0.4 API decisions must be checked against the immutable source and the dedicated 2.0.4 integration design linked above. The pinned Rust API has distinct native online and offline recognizer types. The Qwen3 path in v2.0.1 uses `OfflineQwen3ASRModelConfig` inside `OfflineRecognizerConfig`. The example named `qwen3_asr_simulate_streaming_microphone.rs` combines VAD with repeated offline Qwen decoding of speech prefixes/segments. That can provide experimental interim text, but it is not native online streaming through `OnlineRecognizer`.



Use the terminology consistently:

- **Native streaming:** model is configured in `OnlineRecognizerConfig`, accepts a stream of audio chunks, and supports incremental decode/endpoint/reset.
- **Utterance/offline:** model is configured in `OfflineRecognizerConfig` and decodes a bounded completed utterance.
- **VAD-assisted simulated streaming:** application repeatedly runs an offline recognizer on a prefix or VAD-delimited segment. This costs repeated inference and must be benchmarked separately; do not count it as native streaming capability.

For the historical v2.0.1 adapter sketch, see [Sherpa-ONNX Rust ASR integration design](SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md).

Pinned v2.0.1 source evidence:
- `OfflineQwen3ASRModelConfig` and the offline Qwen example: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/rust-api-examples/examples/qwen3_asr.rs
- Qwen simulated-streaming example (VAD + offline recognizer): https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/rust-api-examples/examples/qwen3_asr_simulate_streaming_microphone.rs
- Online model configuration and API: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs

## Updated Nemotron 3.5 evidence — 12 December 2026

The vendor's current model card describes **40 language-locales**, while the Hugging Face model page metadata separately displays **35 languages**. These are different counts: use locale-level coverage records, not a single marketing language count. The vendor's tier table separates the 40 locales into:

- **19 transcription-ready** locales.
- **13 broad-coverage** locales that can transcribe out of the box but have materially higher reported error rates.
- **8 adaptation-ready** locales that the tokenizer recognises but which require fine-tuning before full transcription.

Therefore, "40 language-locales" must never be represented as 40 verified, production-ready Brightdesk languages. Track every locale and tier independently, then require Brightdesk's own test and platform evidence before changing its status.

**Australian English is not listed.** The vendor lists English (en-US, en-GB), not en-AU. Nemotron 3.5 is therefore a research candidate for the broader streaming prototype, but it does not satisfy the first Australian-English acceptance requirement on published evidence. Do not silently map en-AU to en-US or en-GB, and do not preselect it as an en-AU pack. Any attempt to use it for Australian speakers must be an explicitly labelled research comparison with a lawful en-AU evaluation set, native-speaker review, and measured WER/CER and latency. The vendor's FLEURS results are model-reported benchmark data, not Brightdesk measurements; its own documentation notes normalization limitations across locales.

The vendor's model card says its training mixture includes the proprietary NVIDIA Riva multilingual ASR training set alongside public corpora such as Granary, Multilingual LibriSpeech, Common Voice, FLEURS and VoxPopuli/Europarl-ASR, and that synthetic labels are also used. The model page declares OpenMDW-1.1. That licence grants rights in the Model Materials distributed under it and requires the licence text plus applicable copyright/origin notices when redistributing those materials; it does not turn every separately named training dataset, software tool or source artifact into an OpenMDW-licensed item. Keep the model weights, model notices, training-data provenance, converter/export tools, runtime and native libraries as separate evidence records. Do not redistribute training datasets or assume all upstream materials inherit the model's licence.

### Exact Sherpa export path

The immutable Sherpa-ONNX v2.0.4 source tree contains a first-party `scripts/nemo/nemotron-3.5-asr-streaming-0.6b` exporter and documents the ONNX package layout, per-stream language prompt and automatic-language mode. Its export script exposes 80, 160, 320, 560 and 1,120 ms chunk-size options. This confirms a concrete Sherpa integration path exists in the pinned source; it does not validate the export, Brightdesk Rust adapter, CPU footprint, or packaged Windows/macOS/Linux operation.

The exporter instructions currently install NeMo from the moving Git `main` branch. **Do not run that command for a reproducible Brightdesk export.** Prefer a pre-exported official Sherpa model archive after its exact asset bytes are independently hashed and its contents/licences/notices are inventoried. If a Brightdesk-controlled re-export becomes necessary, first pin the exact NeMo source commit and every Python/build dependency, record conversion inputs/toolchain/output hashes, and reproduce the export in a network-blocked build after controlled intake.

The Sherpa model files are optional resource-pack content, not application runtime binaries. Do not auto-download them from Sherpa, NVIDIA or Hugging Face while dictation starts. Deliver any model only through the separately approved Brightdesk-controlled, user-initiated resource flow, with explicit size, language, licence and storage information. Until archive hashes, native runtime linkage, model rights, offline installation and actual end-to-end tests pass, keep the model unadmitted and disabled.

Sources reviewed on 12 December 2026:
- NVIDIA [Nemotron 3.5 ASR model card](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) — locale tiers, model-reported quality, training/evaluation datasets and OpenMDW-1.1 declaration.
- NVIDIA [Nemotron ASR model card](https://build.nvidia.com/nvidia/nemotron-asr-streaming/modelcard) — distinction between the English and multilingual profiles.
- OpenMDW [1.1 FAQ](https://github.com/OpenMDW/OpenMDW/blob/main/1.1/FAQ-1.1.md) — Model Materials scope and redistribution notice requirements.
- Sherpa-ONNX [v2.0.4 Nemotron exporter README](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/scripts/nemo/nemotron-3.5-asr-streaming-0.6b/README.md) and [exporter source](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/scripts/nemo/nemotron-3.5-asr-streaming-0.6b/export_onnx.py).

## Secondary runtime comparison: NVIDIA NeMo-Speech.cpp v0.3.1 — 12 December 2026

As of 12 December 2026, the official NVIDIA repository lists **NeMo-Speech.cpp v0.3.1** as its latest tagged release (published 2 December 2026; signed tag). This is a new comparison candidate for the native recognizer layer, not an approved dependency or a change to the current Sherpa-ONNX research decision.

### Why it is worth a bounded proof of concept

- The v0.3.1 tag exposes a documented **stable C ABI v1** under `include/nemo_speech/asr.h`. Opaque recognizer/stream/result handles keep C++ implementation types and exceptions behind the boundary.
- The public C API directly maps to the existing Brightdesk provider-neutral recognizer contract: create a recognizer from a local model path; start a streaming recognizer; push mono float32 PCM; pull interim/final results; finish a stream; read transcript, finality, language and confidence; then release the stream/result/recognizer handles.
- The SDK accepts mono float32 audio at 8–96 kHz and resamples internally. Brightdesk's worker already hands off bounded mono float32 audio outside the microphone callback, so a small isolated Rust FFI adapter is technically plausible.
- The release supports CPU, CUDA, Vulkan and Metal backends. The official release page lists Linux and Windows x86-64/ARM64 targets and Apple Silicon macOS assets. The CMake package provides an ASR component target (`NeMoSpeech::ASR`); the project also documents native source builds for Windows, macOS and Linux.
- The official `cpu-asr` preset is a narrower starting point than the full server profile. A Brightdesk build must explicitly disable unused CLI microphone capture, HTTP, gRPC, NMT, TTS, speech-LLM, examples and test/tool extras, then verify the actual resolved dependency graph. Do not link the vendor CLI, launch an HTTP server, or rely on its installer as the product's runtime.

### Model, locale and resource limits

The v0.3.1 model index pins the Nemotron 3.5 ASR checkpoint revision `1c8deaecc64b91f034d73e08dd8b64625eb3395d`, declares NVIDIA OpenMDW 1.1, and records a Q8_0 GGUF of **741,548,352 bytes** with upstream-published SHA-256 `a5c435f294eea8f88ce68dd27b8c3bfea7f777cb2fbba04fcd30eaa555f429ae`. That is about 707 MiB. This is upstream metadata, not an independently verified Brightdesk file hash.

The model page describes 40+ language-locales and the runtime documentation gives `en-US` and `es-ES` as examples. The earlier locale-by-locale review still applies: published material does not list `en-AU`. A runtime wrapper cannot turn this into Australian-English support. Do not alias `en-AU` to `en-US` or `en-GB`, auto-select it for Australian users, or mark it supported without a separate en-AU corpus, native-speaker review and measured WER/CER/latency. The published 19/13/8 readiness tiers and their limitations remain applicable.

The CLI and installer manage model discovery and can automatically download a missing indexed default. **Brightdesk must not use those download paths.** The native C API accepts a local model path supplied by the embedding application, so any future prototype should load only a previously admitted, Brightdesk-controlled model file. No model is downloaded when dictation starts. Model delivery, exact file hashes, OpenMDW notices, source provenance, offline install and removal remain separate resource gates.

### C API fit and session semantics

A prototype adapter would map:

- `nemo_speech_asr_create` to model/session construction, using a local path and an explicitly selected CPU backend first.
- `nemo_speech_asr_streaming_recognize`, `nemo_speech_asr_stream_push_f32` and `nemo_speech_asr_stream_next` to the existing worker's streaming recognition lifecycle.
- `nemo_speech_asr_result_transcript`, `nemo_speech_asr_result_is_final`, `nemo_speech_asr_result_confidence` and language accessors to validated Brightdesk transcript segments and diagnostics.
- `nemo_speech_asr_stream_finish` and `nemo_speech_asr_stream_close` to normal stop/cancel and resource cleanup.

The C API documents a result queue where `stream_next` can return no result yet, and `interim_results` is a request option. Results carry a confidence value, but **no calibrated threshold for any Brightdesk model/locale pair is supplied**. Spoken commands must stay literal-only until their exact recognizer confidence is measured and calibrated.

The public API exposes phrase/end-of-utterance handling (`stream_force_endpoint`) and explicit stream finish. It does **not** document a dedicated whole-session inactivity-timeout event matching Brightdesk's `RecognitionSessionEvent::AutomaticTimeout`. Do not map phrase endpointing or a short silence to turning the microphone off. If the runtime is selected, implement and test a separate, carefully defined session-inactivity policy in the Brightdesk adapter; do not invent a duration or treat ordinary phrase boundaries as terminal session completion.

### Engineering and admission blockers

- Pin the signed v0.3.1 source tag and all Git submodule commit IDs. The CMake build requires CMake 3.26+, Ninja and C++17; platform-specific compilers/SDKs are still required. Prove a network-blocked build using only pre-provisioned, integrity-verified source/dependency inputs.
- Review the exact `cpu-asr` dependency graph, build flags and produced binaries per target. The project uses ggml/llama.cpp, SentencePiece and platform-specific support. Its third-party notice also lists optional KenLM/Flashlight, OpenSSL, normalization components and other code; do not include optional components by default, and review every dependency actually linked into each Brightdesk artifact.
- Preserve the NVIDIA runtime Apache-2.0 license and all applicable third-party notices. The model's OpenMDW-1.1 licence is separate from the runtime licence and from any training-data/tool rights.
- Independently download and hash the exact GGUF bytes against the upstream digest; inspect model contents, attribution and licence. Prove load and unload without network access.
- Build and test the CPU ASR library and its C API wrapper on Windows, macOS and Linux. Then test a Metal build on Apple Silicon and evaluate Vulkan only where the relevant driver path is supported. Do not infer platform support merely from upstream release assets.
- Measure first load, resident memory, streaming partial latency, sustained CPU/RAM, battery/thermal behaviour, pronunciation and transcription quality by locale. The README's CPU streaming benchmark is for the separate English Nemotron Speech Streaming model, not proof of equivalent Nemotron 3.5 multilingual performance.
- Confirm thread ownership, buffer bounds, cancellation, result ownership, exception-free FFI behavior, and deterministic stream/recognizer destruction under capture failure, device loss and application shutdown.

### Decision

Keep **Sherpa-ONNX 2.0.4 as the current primary Rust integration design** and add NeMo-Speech.cpp v0.3.1 as a bounded secondary comparator. Do not add either runtime to the customer build, commit native binaries or model weights, or change language support claims yet. A CPU-only C API proof of concept should compare real-time partial latency, en-AU suitability, package size, memory and licence/offline burden using the same licensed fixtures and acceptance thresholds. Only evidence from that comparison can justify changing the primary runtime decision.

Sources checked against the immutable v0.3.1 tag and official release page:
- NVIDIA [NeMo-Speech.cpp v0.3.1 release](https://github.com/NVIDIA/NeMo-Speech.cpp/releases/tag/v0.3.1) — latest tagged release observed on 12 December 2026, platform assets and signed tag.
- NVIDIA [native SDK guide](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/docs/sdk.md) and [stable ASR C header](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/include/nemo_speech/asr.h) — streaming C API, input format, result ownership and ABI.
- NVIDIA [ASR model guide](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/docs/asr/models.md) and [pinned model index](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/models/index.json) — model selection, file size, revision and upstream hash.
- NVIDIA [CMake presets](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/CMakePresets.json), [build guide](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/docs/build.md), and [third-party notices](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/THIRD_PARTY_NOTICES.md) — build targets, platform requirements and dependencies.
- NVIDIA [runtime licence](https://github.com/NVIDIA/NeMo-Speech.cpp/blob/v0.3.1/LICENSE) — Apache-2.0; keep separate from the model's OpenMDW-1.1 licence.

## Prototype test plan

Before any model is marked usable:

1. Use only properly licensed, consented, non-customer evaluation recordings and public test material whose terms permit this evaluation.
2. Record the exact model revision, archive hash, tokenizer, runtime, CPU architecture, OS, audio format, sample rate, channel layout, and decode settings.
3. Test explicit language selection, automatic identification, low-confidence fallback, language correction, and unsupported-language handling.
4. Measure streaming latency from end of audio chunk to partial/final segment, not just whole-utterance duration.
5. Measure word/character error rates by language and locale, with native/fluent-speaker review of transcription errors, names, code-switching, punctuation, and script fidelity.
6. Test RTL text, combining marks, diacritics, tone marks, script/region tags, numbers, punctuation, and locale-specific spacing.
7. Measure cold model load, warm-up, peak RAM, CPU utilisation, thermal behaviour, and real-time factor on representative low-, mid-, and high-resource hardware.
8. Test cancellation, reset, device loss, malformed audio, corrupt/missing weights, and deterministic shutdown.
9. Repeat on each intended OS/architecture. An OS is not supported until its build, package, microphone permission, model loading and shutdown evidence passes.
10. Publish coverage status per language + locale + mode + platform: verified, usable with limitations, experimental, or not yet available.

The initial evaluation should compare Nemotron and Qwen on their actual overlapping language tags and include Australian English, a non-Latin script, a right-to-left script, and a lower-resource language only where the candidate explicitly claims support. Do not invent a model-language pairing from a broad marketing statement.

## Resource delivery and privacy

- Model packs are optional, large language resources. Do not silently download them from model vendors at runtime.
- Deliver approved packs through the Brightdesk-controlled language-resource process after rights and integrity checks, or include them in a separately chosen offline package.
- Show the resource name, version, language coverage, disk footprint, licence/notice, and source before installation.
- Recognition remains local. Audio, transcript, model prompts, embeddings, and document text are not uploaded.
- Provide a clear uninstall path for an optional pack; uninstalling it must not remove unrelated user documents or settings.
- Do not claim that installed models cover every dialect or every speaker of a listed language.

## Next decision gate

Proceed with a small local prototype comparison using the approved provider-neutral contract. Do not yet choose a default customer model, commit model binaries, add a runtime download feature, change installer contents, or mark any language verified. The decision must follow the measured results, complete model/data rights review, offline package proof, and owner approval.

## Sources

- Qwen3-ASR official repository: https://github.com/QwenLM/Qwen3-ASR
- Qwen3-ASR-0.6B model card: https://huggingface.co/Qwen/Qwen3-ASR-0.6B
- Sherpa Qwen3-ASR model/export guide: https://k2-fsa.github.io/sherpa/onnx/qwen3-asr/
- Sherpa Nemotron 3.5 streaming guide: https://k2-fsa.github.io/sherpa/onnx/nemo/nemotron-streaming.html
- NVIDIA Nemotron 3.5 streaming ASR model card: https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b
- OpenMDW-1.1 licence and FAQ: https://www.nvidia.com/en-us/agreements/open-model-license/
- Official Whisper project: https://github.com/openai/whisper
- Whisper model card: https://github.com/openai/whisper/blob/main/model-card.md
- Meta MMS-1B-all model card: https://huggingface.co/facebook/mms-1b-all
- Sherpa-ONNX model pack release and published asset digests: https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models
