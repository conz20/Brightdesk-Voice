# Historical Sherpa-ONNX 2.0.1 Rust ASR integration design

**Review date:** 13 November 2026  
**Status:** historical implementation sketch for v2.0.1 only. It is not a current runtime integration specification. Use the [Sherpa-ONNX 2.0.4 candidate audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md) and [2.0.4 integration design](SHERPA-ONNX-2.0.4-RUST-ASR-INTEGRATION-DESIGN.md) before implementing a runtime adapter. This file does not add the Sherpa crate, native libraries, model weights, or runtime download behavior to Brightdesk.

## Purpose

Connect Sherpa-ONNX 2.0.1 to the existing Brightdesk provider-neutral `LocalRecognizer` / `LocalRecognitionSession` contract without coupling product code to Sherpa types. All audio processing and recognition must remain on-device. The microphone callback must continue to do bounded sample conversion and hand-off only; inference belongs on the recognition worker.

The exact upstream release used for this design is v2.0.1, tag commit `af2d8d81dbfa61c4cea4c568da78f3982edca005`.

## The two recognition paths are not interchangeable

### Native streaming — evaluate Nemotron first

Use Sherpa's `OnlineRecognizer` and `OnlineRecognizerConfig` for a model which is actually supported by the Online API.

The v2.0.1 Rust API exposes the streaming transducer configuration as:

- `config.model_config.transducer.encoder`
- `config.model_config.transducer.decoder`
- `config.model_config.transducer.joiner`
- `config.model_config.tokens`
- `config.enable_endpoint = true`
- `config.decoding_method = Some("greedy_search".into())`

The release's `streaming_zipformer.rs` demonstrates the native online lifecycle: create the recognizer, create an online stream, feed each audio chunk with `accept_waveform`, drain ready work with `is_ready` / `decode`, read the result, and use endpoint/reset or `input_finished` for the final drain.

The Nemotron streaming guide classifies Nemotron as a NeMo streaming transducer. The C API documents automatic recognition of this transducer family from the decoder output node count, so the Rust adapter should use the transducer fields above and verify the exact 0.6B checkpoint against the pinned runtime. Do not set an invented model type or claim support based only on a model card.

Brightdesk mapping:
- Advertise `RecognitionMode::Streaming` only for a model pack whose exact runtime/model pair has passed the streaming tests.
- Feed each borrowed mono F32 chunk to the same session stream on the recognition worker.
- Drain all ready decode work after each chunk.
- Preserve result text exactly. Emit partial updates only when the recognizer actually provides new text.
- On endpoint, emit the completed segment and reset the online stream according to the runtime lifecycle.
- After capture stops, call `input_finished`, drain ready decode work, emit the final result, then release stream and recognizer objects.

### Utterance/offline — Whisper and Qwen3-ASR

Use Sherpa's `OfflineRecognizer` for Whisper and Qwen3-ASR in the v2.0.1 Rust API.

The Whisper example uses `OfflineWhisperModelConfig` with encoder, decoder, language, task and token-timing settings. The Qwen example uses `OfflineQwen3ASRModelConfig` with conv-front-end, encoder, decoder and tokenizer paths. Both then create an offline stream, accept the waveform, call `decode`, and read the completed result.

Important Qwen distinction:

- The v2.0.1 Rust `OnlineModelConfig` does not contain an `OnlineQwen3ASRModelConfig`; the Qwen model configuration is in `OfflineModelConfig`.
- The published `qwen3_asr_simulate_streaming_microphone.rs` example says it uses Silero VAD and repeatedly runs the offline Qwen recognizer on detected speech/prefix segments.
- That is a VAD-assisted, repeated offline decode experience. It is **not** the same as a native `OnlineRecognizer` streaming model and must not be described as such.

Brightdesk mapping:
- Whisper and Qwen3-ASR are initially `RecognitionMode::Utterance` in the Rust adapter.
- Retain audio only in a strict, configured, bounded utterance buffer on the worker. Never grow a vector without an upper limit.
- At a VAD boundary or explicit finish, submit the complete utterance to the offline recognizer and emit a final segment.
- If the later prototype evaluates repeated prefix decoding for interim text, label it as experimental VAD-assisted partial output, measure its repeated inference cost, and keep it distinct from native streaming capability.
- Do not fabricate partial segments from final-only output.

## Brightdesk adapter boundary

The future adapter should live in a dedicated Rust crate/module that implements the existing provider-neutral contracts. Product crates must not depend directly on `sherpa_onnx`.

1. Validate a local model-pack manifest before loading anything: model ID/version, expected model family, exact file list, file sizes, SHA-256 values, BCP 47 language claims, supported mode, sample format/rate, licence/notice reference, and provenance record.
2. Resolve every model path inside the selected installed pack directory. Reject missing files and path escapes. Do not look up model files by downloading them or querying vendor URLs at runtime.
3. Validate the `RecognitionRequest` against the pack's independently reviewed capabilities before creating a native session.
4. Configure mono F32 input at the exact sample rate required by that model pack. Keep resampling outside Sherpa and outside the microphone callback.
5. Construct the native recognizer on the recognition worker, not in the capture callback. Convert a failed native `create` result into a content-free `RecognitionError::ModelLoadFailed`.
6. Keep native stream/recognizer ownership inside the adapter session. Destroy it deterministically on finish, cancel, failed start, and drop.
7. Map only recognizer output text and verified timing/language metadata into Brightdesk transcript segments. Preserve Unicode, right-to-left text, combining marks and punctuation exactly; never translate or transliterate.
8. Do not print, log, upload or retain audio samples or dictated text. Native debug output must be disabled for production builds unless a separate privacy review approves a narrowly scoped diagnostic.
9. Keep VAD, endpointing and punctuation as separate, explicitly configured capabilities. Do not infer model support from the existence of a Sherpa API.

For offline models, the maximum utterance size must be explicit in the model/session configuration. The adapter must return a typed bounded-input error rather than retaining unlimited audio. The cap must be chosen and measured per model/hardware profile before the first real model is enabled.

## Native runtime build and offline policy

The exact wrapper and sys crate are both version 2.0.1 and declare Apache-2.0. The wrapper defaults to the `static` feature; `shared` is the alternative. The project must not decide between them from archive size alone. Compare extracted native components, notices, startup/loading behavior, installer impact, executable size, dynamic-library deployment, and all three desktop platforms before selecting a linkage mode.

The v2.0.1 sys build script has two important environment controls:

- `SHERPA_ONNX_ARCHIVE_DIR`: points to a pre-provisioned archive directory. The file name must exactly match the target and linkage mode that the build script expects. If the variable is set but the expected file is missing, the script returns an error. This is the preferred archive intake path for Brightdesk because it prevents the script's ordinary network-download fallback.
- `SHERPA_ONNX_LIB_DIR`: points to an already extracted native-library directory. The script checks that the path is a directory; it does **not** verify the identity or SHA-256 of the files inside it. Brightdesk must verify the archive and extracted file inventory before using this override.

Required build sequence:

1. Provision only the exact v2.0.1 archive selected for the target OS, architecture, and linkage mode.
2. Verify the downloaded bytes against the official release digest independently before admitting them to the build cache.
3. Preserve archive name, source URL, SHA-256, byte size, retrieval date, extracted file inventory and all licence/notice evidence in the provenance records.
4. Set `SHERPA_ONNX_ARCHIVE_DIR` to the controlled directory. Keep the native archive outside Git; do not commit binary archives to this source repository.
5. Block outbound network access during dependency resolution/build verification. A missing or mismatched pre-provisioned archive must fail the build rather than trigger a third-party download.
6. Generate and review Cargo.lock with Rust 1.99.1, including the wrapper, sys crate, build dependencies, native components and platform-specific libraries.
7. Independently review ONNX Runtime and every extracted native component; the Apache-2.0 wrapper/sys licence alone does not clear their notices or redistribution terms.

Do not add Sherpa to the workspace manifest until the exact Cargo.lock can be generated and the offline, native dependency and platform checks can be completed. The approved crate direction does not waive these gates.

## Prototype order

1. Implement and compile one Sherpa adapter behind the Brightdesk provider-neutral contract using the exact pinned runtime.
2. Start with the official Whisper `tiny.en` utterance baseline, after generating and verifying its ONNX conversion from the official checkpoint.
3. Test one Nemotron streaming pack as the native partial/final path, after its model/data rights and local package are cleared.
4. Test Qwen3-ASR-0.6B int8 as a multilingual offline path; treat its VAD-assisted repeated decode as experimental and measure CPU cost/latency.
5. Compare accuracy, latency, cold load, peak RAM, CPU use, endpoint behavior, cancellation and clean shutdown using consented, lawful evaluation recordings.
6. Repeat on Windows, macOS and Linux independently. No platform or language is marked supported until its exact build, model pack, quality review, licence review and hardware tests pass.

## Pinned upstream evidence

- Sherpa-ONNX v2.0.1 tag: https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.1
- Exact Rust wrapper source and setup notes: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/sherpa-onnx/rust/sherpa-onnx/src/lib.rs
- Exact online Rust API: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs
- Exact Whisper Rust example: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/rust-api-examples/examples/whisper.rs
- Exact streaming Rust example: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/rust-api-examples/examples/streaming_zipformer.rs
- Exact Qwen3 Rust example: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/rust-api-examples/examples/qwen3_asr.rs
- Exact Qwen3 simulated-streaming microphone example: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/rust-api-examples/examples/qwen3_asr_simulate_streaming_microphone.rs
- Exact native build script: https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v2.0.1/sherpa-onnx/rust/sherpa-onnx-sys/build.rs
- Sherpa-ONNX v2.0.1 native release archives: https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1
