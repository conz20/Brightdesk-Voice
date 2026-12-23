# Moonshine Voice v0.1.6 streaming ASR candidate review

**Reviewed:** 19 December 2026  
**Upstream release:** `v0.1.6`, published 6 November 2026  
**Source commit:** `d8d8fa29d05ca67441a7719e70099f9f48917a93`  
**Status:** preferred live-ASR candidate for a controlled Brightdesk prototype; **not admitted, bundled, or connected to the native host**.

This review supersedes the older `MOONSHINE-TINY-EN-MODEL-CANDIDATE-REVIEW.md` only as the current *streaming* candidate assessment. The older Sherpa-ONNX/Moonshine v1 utterance candidate remains a separate historical comparison. No upstream source, binary or model bytes have been copied into Brightdesk Voice.

## Why this is now the leading candidate

The official Moonshine Voice v0.1.6 release publishes a C/C++ library and an explicit streaming speech-to-text API. Its C API accepts 16 kHz float PCM, provides create/start/add-audio/transcribe/stop/free operations, and returns incremental transcript lines with stable line IDs and update/completion flags. That is a much closer fit to Brightdesk's shared native capture/recognition architecture than the older Moonshine v1 utterance model.

The native CPAL capture layer can remain the owner of microphone access. A reviewed adapter can feed resampled mono float PCM to Moonshine on a worker thread, then map changed transcript lines into Brightdesk V1 `partial` and `final` events. The C++ example is a transcription engine only: the example documentation explicitly says its C++ API does not contain the higher-level microphone-capture or download components. Brightdesk must keep capture inside its own native host and must not use Moonshine's automatic downloaders.

## Exact release and packaged platform binaries

The upstream release API reports tag `v0.1.6`, published `2026-11-06T05:49:24Z`. Its prebuilt native-library assets include:

| Platform asset | Size | Upstream SHA-256 |
|---|---:|---|
| Linux x86-64 | 14,692,231 bytes | `0e6074838d47f174b0188533f1819d502f376e77dccb771df5c09380737b76ec` |
| Linux ARM64 | 13,423,532 bytes | `1e0a88f27c428cab43590ce1635fe122406ef9e70236b58d077daf4b95cf162c` |
| macOS ARM64 | 27,367,977 bytes | `809555a4e2c9a6972c0960a4cbf08b95121763ca17bce69f817adaac3b804fd0` |
| Windows x86-64 | 26,893,671 bytes | `9e33fa88c1dd627314072ffe005af94888515c534cc599617462bc72ed3770f3` |

The v0.1.6 release does **not** list prebuilt native-library archives for Intel macOS or Windows ARM64. Those targets would require a separately reviewed source build and CI/hardware acceptance. Do not mark those architectures supported based on the available archives.

The Linux archive contains `libmoonshine.so` and its adjacent `libonnxruntime.so.1`; the upstream C++ example uses an origin-relative library search path. macOS ships a static `libmoonshine.a`; Windows ships `moonshine.lib`. These are third-party binary distributions and must pass Brightdesk's binary provenance, file hash, dependency, licence and notice admission before being redistributed.

The release assets are linked here for review only; they have not been downloaded, copied or committed to Brightdesk:
- [Moonshine Voice v0.1.6 release](https://github.com/moonshine-ai/moonshine/releases/tag/v0.1.6)
- [Linux x86-64 archive](https://github.com/moonshine-ai/moonshine/releases/download/v0.1.6/moonshine-voice-linux-x86_64.tar.gz)
- [Linux ARM64 archive](https://github.com/moonshine-ai/moonshine/releases/download/v0.1.6/moonshine-voice-linux-arm64.tar.gz)
- [macOS ARM64 archive](https://github.com/moonshine-ai/moonshine/releases/download/v0.1.6/moonshine-voice-macos-arm64.tar.gz)
- [Windows x86-64 archive](https://github.com/moonshine-ai/moonshine/releases/download/v0.1.6/moonshine-voice-windows-x86_64.tar.gz)

## Streaming models and licence selection

The official v0.1.6 model catalogue lists these streaming speech-to-text models:

| Language | Streaming model | Parameters | Upstream score | Metric |
|---|---|---:|---:|---|
| English | Tiny / Small / Medium | 34M / 123M / 245M | 12.00% / 7.84% / 6.65% | WER |
| Arabic | Tiny | 34M | 15.5% | WER |
| German | Tiny / Small | 34M / 123M | 12.0% / 7.5% | WER |
| Japanese | Tiny / Small | 34M / 123M | 19.7% / 17.2% | CER |
| Mandarin | Tiny | 34M | 16.1% | CER |
| Spanish | Tiny / Small | 34M / 123M | 6.2% / 4.9% | WER |
| Tagalog | Tiny | 34M | 14.9% | WER |
| Vietnamese | Tiny | 34M | 9.4% | WER |

The reported scores are upstream evaluation results, **not Brightdesk tests**. English WER is the upstream Open ASR Leaderboard average across eight datasets, measured on floating-point reference models; the shipped quantized models have separate reported LibriSpeech-clean results. Non-English figures are seeded 400-clip evaluations; Japanese and Mandarin use no-space character error rate rather than WER. These results are not directly comparable across languages or evaluation sets.

Korean and Ukrainian do not have a published streaming model in this catalogue. Their currently listed models are legacy non-streaming Community models. They must not be selected for Brightdesk without a separate lawful licence change.

### Licence findings

The upstream licence says the Moonshine Voice code is MIT except code under `core/third-party`, which follows its respective upstream licences. The model policy states that all streaming STT models are MIT, including the multilingual streaming models listed above. Legacy non-streaming models in languages other than English remain under the non-commercial Moonshine Community License; the upstream v0.1.6 list identifies Arabic Base/Tiny, Japanese Base/Tiny, Korean Base/Tiny, Mandarin Base/Tiny, Spanish Base, Ukrainian Base/Tiny and Vietnamese Base/Tiny as Community-licensed exceptions.

Brightdesk's candidate allowlist must include only exact model architectures confirmed as streaming and MIT at the pinned version. Do not select a language's legacy non-streaming fallback, TTS/G2P data, speaker-identification assets or unrelated model packs from this assessment.

The MIT model licence does not complete the binary dependency audit. The upstream repository has a `core/third-party` area with its own notices; the native binary bundles ONNX Runtime and may include other compiled components. Before shipping, inspect the exact release source/binaries, each vendored subfolder licence, all runtime libraries, copyright notices and platform-specific redistribution requirements. The current Brightdesk third-party inventory is not yet sufficient to admit this runtime.

## Native API fit and lifecycle requirements

The official C API documents the following shape:

1. Load the model files using the correct streaming architecture, with the model assets available locally.
2. Create and start one stream for the Brightdesk session.
3. Feed new 16 kHz float PCM samples through `moonshine_transcribe_add_audio_to_stream`.
4. Call `moonshine_transcribe_stream` at a controlled cadence to obtain changed transcript lines.
5. On Stop, stop the stream, drain one final transcript update, then free the stream and transcriber.
6. On Cancel, discard provisional results, stop capture, free the stream and release the transcriber without inserting unconfirmed text.

For streaming models, the model pack includes multiple named files such as `frontend.ort`, `encoder.ort`, `adapter.ort`, `cross_kv.ort`, `decoder_kv.ort`, `streaming_config.json` and `tokenizer.bin`. The C API's `moonshine_load_transcriber_from_memory_files` accepts named buffers for this architecture, but the caller must keep those buffers alive for the lifetime of the transcriber. This means Brightdesk needs a bounded, explicit model-pack owner and must not free or mutate model bytes while inference is active.

Moonshine transcript storage is owned by the transcriber and remains valid only until the next call on that transcriber or until it is freed. The adapter must copy changed line text and metadata before making the next API call. Stable upstream line IDs map to Brightdesk segment IDs; changed incomplete lines become higher-revision partial events; a line marked complete becomes a final event and must never be revised. Brightdesk's own V1 event sequence remains assigned by the trusted host, not by the recognizer.

The upstream C++ binding is not a microphone permission manager and does not perform device capture or model downloads. Keep microphone ownership in CPAL, do all resampling and inference on bounded worker queues, never block the real-time audio callback, and never forward PCM, model paths or native handles into product renderer IPC.

## Australian English and accuracy gate

The upstream English models are trained/evaluated on general English datasets; the published catalogue does not provide a separate Australian-English (`en-AU`) benchmark. The results above do not prove Australian accent or vocabulary accuracy. Before the Voice host marks `en-AU` as supported, Brightdesk must run an authorised, locally held evaluation set containing Australian accents, names, numbers, punctuation, abbreviations, varied microphones, quiet speech and background noise. Do not upload any recordings or transcripts to an external service.

For first implementation bring-up, compare English Tiny Streaming and Small Streaming on the same machines and test samples. Tiny has the smallest listed parameter count; Small reports a lower upstream leaderboard WER but uses substantially more parameters. Do not hard-code a model choice before CPU/RAM, warm-up, steady-state latency, transcription quality and long-session memory have been measured on the actual supported desktop targets.

## Brightdesk offline admission plan

Before changing the native host from `model-unavailable`:

1. Pin the upstream tag and full source commit above. Obtain the matching binary package for each supported platform and independently recalculate the published SHA-256 values.
2. Inventory every included header, library, ONNX Runtime binary, source third-party folder, licence text and redistribution obligation. Produce a complete dependency/notice record; metadata presence alone is not approval.
3. Obtain the exact streaming-model file manifest for each selected language and architecture. Independently verify every file size and SHA-256, preserve the model licence and provenance, and create a Brightdesk-signed model pack.
4. Put model packs in the Brightdesk-controlled Resource-Delivery release process. Install them locally as part of an explicit product/runtime installation or update. Do not call upstream download helpers, CDN URLs, Hugging Face URLs or any remote fallback at runtime.
5. Implement the C API adapter behind the trusted native host. Keep capture and ASR local; use bounded PCM buffers and worker threads; copy transcript strings before the next upstream API call; map updates to the existing Brightdesk V1 event contract.
6. Add tests for start/stop/cancel races, device loss, provider failure, malformed model assets, long-session memory bounds, output sequencing and no-audio persistence.
7. Build and test Linux x86-64/ARM64, macOS ARM64 and Windows x86-64. Build Intel macOS and Windows ARM64 from source before claiming those targets. Complete platform signing/packaging checks.
8. Run local Australian-English quality/performance evaluations and the supported-language acceptance suite with networking disabled.

## Brightdesk model-pack metadata contract

Brightdesk now defines a separate validation schema for this candidate at `schemas/moonshine-streaming-model-pack.schema.json`, with a metadata-only example at `data/moonshine-streaming-model-pack.example.json`. The shared signed/local model-pack validator selects it explicitly via `--schema`; `npm run validate:moonshine-model-packs` exercises the sample as part of `npm run check`.

The example intentionally declares **no artifact files**, `research-candidate` status, an upstream-declared (not independently approved) MIT notice, and an upstream-only English claim. The validator does not download upstream binaries or weights. It does not establish model integrity, approve redistribution, certify `en-AU`, or allow the native host to start. Actual file hashes, binary provenance, dependency notices, model-pack signing and local quality evidence are still required before a pack may change to `approved-for-local-delivery`.

## Decision

**Preferred live streaming candidate:** Moonshine Voice v0.1.6 C API with the English Tiny and Small Streaming models as comparative bring-up options. The listed streaming models for Arabic, German, Japanese, Mandarin, Spanish, Tagalog and Vietnamese are additional potential language packs, subject to the same offline, quality and licensing admission.

**Not approved for shipping or use yet:** no Moonshine runtime binary, model weight, automatic downloader, legacy Community model, TTS model or upstream recognizer code is included in Brightdesk. The native host must continue returning `model-unavailable` until a fully audited, locally installed model and the actual capture-to-transcript path have passed exact-head tests.

## Upstream sources

- [Moonshine Voice v0.1.6 release and binary asset hashes](https://api.github.com/repos/moonshine-ai/moonshine/releases/tags/v0.1.6)
- [v0.1.6 model catalogue](https://github.com/moonshine-ai/moonshine/blob/v0.1.6/docs/models/available-models.md)
- [v0.1.6 accuracy methodology and reported scores](https://github.com/moonshine-ai/moonshine/blob/v0.1.6/docs/models/accuracy.md)
- [v0.1.6 licence policy](https://github.com/moonshine-ai/moonshine/blob/v0.1.6/docs/license.md)
- [v0.1.6 C API](https://github.com/moonshine-ai/moonshine/blob/v0.1.6/core/moonshine-c-api.h)
- [v0.1.6 C++ example and runtime-library layout](https://github.com/moonshine-ai/moonshine/blob/v0.1.6/examples/c%2B%2B/README.md)
- [v0.1.6 offline model-staging documentation](https://github.com/moonshine-ai/moonshine/blob/v0.1.6/docs/using/downloading-models.md)
