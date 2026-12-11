# Sherpa-ONNX 2.0.4 Rust recognition integration design

**Review date:** 10 December 2026  
**Status:** implementation design only; no Sherpa dependency, native archive, or model weights have been added to the workspace.  
**Runtime candidate:** Sherpa-ONNX 2.0.4, exact upstream tag `4d40f91e0ddedf4bc7937aee5a2ca5862785a745`.  
**Scope:** shared local ASR provider for Brightdesk-Voice and the ten existing products.

## 1. Decision and scope

Keep Sherpa-ONNX 2.0.4 as the current Rust ASR runtime candidate. Do not add it to the Cargo workspace or a customer installer until the dependency, native archive, model, and offline-build gates in the [2.0.4 candidate audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md) pass.

The first engineering prototype should exercise two deliberately separate paths:

1. **Offline/utterance baseline:** official OpenAI Whisper `tiny.en` checkpoint, converted from the immutable official checkpoint and run through Sherpa's Rust `OfflineRecognizer`. This is a final-result baseline only. It is not native streaming and is not a multilingual solution.
2. **Native streaming candidate:** a separately admitted Sherpa `OnlineRecognizer` model, with Nemotron 3.5 streaming ASR as a concrete multilingual research candidate. The pinned Sherpa-ONNX v2.0.4 source contains a first-party ONNX exporter and a pre-exported-model package format for this model, so this is a viable engineering path to prototype after archive intake and dependency admission.

**Coverage caveat:** NVIDIA describes 40 language-locales split into 19 transcription-ready, 13 broad-coverage (higher reported error) and 8 adaptation-ready (fine-tuning required). The Hugging Face model metadata separately shows 35 languages. Do not collapse these into a claim of 40 ready languages: only 32 locale entries are described as producing transcription out of the box, and the other 8 require adaptation. The published English entries are `en-US` and `en-GB`; **`en-AU` is not listed**. Nemotron therefore does not satisfy Brightdesk's first Australian-English quality requirement on published evidence. It may be tested as a separately labelled English/multilingual comparison, but do not silently alias en-AU to another locale or mark it supported without an en-AU corpus and native-speaker evaluation.

The vendor lists the proprietary NVIDIA Riva multilingual ASR training set among a training mixture that also includes public corpora and synthetic labels. The model page declares OpenMDW-1.1, but training-data provenance, the conversion source, third-party tools, native runtime and every redistributed artifact remain separate review items. Preserve the OpenMDW licence and all applicable copyright/origin notices for the actual model materials being redistributed. Do not assume the model licence grants rights to redistribute separately listed datasets or tools.

The pinned v2.0.4 exporter README exposes 80, 160, 320, 560 and 1,120 ms chunk sizes. Its current export instructions install NeMo from the moving Git `main` branch. Do not use that instruction for a reproducible Brightdesk export. Prefer the pre-exported Sherpa model archive after controlled intake and independent file hashing; if re-export is necessary, pin the exact NeMo commit and all Python/build dependencies first.

Qwen3-ASR 0.6B is an offline multilingual comparison candidate. Its VAD-assisted repeated offline decoding example must not be presented as native streaming.

A runtime licence does not approve the weights, training data, conversion scripts, native archives or model pack. No candidate in this design is a customer-ready resource or creates a verified language-support claim.

## 1A. Evidence and admission note for Nemotron 3.5

The current external evidence is a research lead, not model admission:

- NVIDIA's [model card](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) lists the three locale tiers and model-reported FLEURS WER/CER. Japanese, Korean and Mandarin use CER; the vendor also notes that text normalization is imperfect across all locales. These numbers are not Brightdesk benchmark results.
- The Hugging Face page header's "35 languages" and the model card's "40 language-locales" refer to different counting units. Keep exact BCP 47 locale entries, tier and task separately.
- The supported-locale table does not list Australian English. No `en-AU` product claim or automatic language mapping may be made from this model.
- The model's source metadata lists a proprietary NVIDIA Riva training set plus named public datasets and synthetic labels. This does not, by itself, establish rights to redistribute any source dataset. Preserve each material's own licence/provenance.
- The exact Sherpa-ONNX v2.0.4 source tree includes [the Nemotron 3.5 exporter README](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/scripts/nemo/nemotron-3.5-asr-streaming-0.6b/README.md) and [export script](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/scripts/nemo/nemotron-3.5-asr-streaming-0.6b/export_onnx.py). Their blob SHAs were checked against the immutable `v2.0.4` tag during this review. The exporter instructions use an unpinned NeMo Git `main`; do not run it for a reproducible release. Use a verified pre-exported archive or pin the conversion source and dependency graph before exporting.
- OpenMDW-1.1 permits use, modification and redistribution of the Model Materials that are provided under that licence, subject to its terms, including preserving the licence and applicable origin/copyright notices. It does not automatically relicense separate corpora, third-party software, or external native libraries.

The model must remain disabled and unadmitted until the exact archive bytes are independently hashed, every extracted file and notice is inventoried, runtime/model compatibility is tested, the offline resource flow is proven, and per-locale Brightdesk quality is independently accepted.

## 2. Provider boundary and crate placement

The current `brightdesk-voice-core` crate has:

- A provider-neutral `RecognizerCapabilities`, `RecognitionRequest`, `AudioChunk` and typed `RecognitionError` contract.
- Public `LocalRecognizer` and `LocalRecognitionSession` APIs.
- A crate-private `recognizer_backend::RecognizerBackend` supertrait that the public recognizer blanket implementation uses.

Because the backend hook is intentionally private, an adapter in a separate downstream Rust crate cannot implement it. The first Sherpa provider must therefore live inside `brightdesk-voice-core`, for example:

```text
crates/brightdesk-voice-core/
  src/
    providers/
      mod.rs
      sherpa_onnx/
        mod.rs
        config.rs
        online.rs
        offline.rs
        error.rs
```

Keep the provider behind an opt-in Cargo feature (proposed name `sherpa-onnx`) and do not make it the default workspace feature. Add the exact optional dependency only after native/dependency admission. Do not expose Sherpa structs, raw model paths, native pointers, or backend error strings to product code.

The core crate currently forbids unsafe code. The adapter must use the safe public Rust wrapper API only; do not add direct FFI or relax the crate's unsafe-code policy. The upstream wrapper's own internal unsafe implementation is a dependency boundary and still requires the pinned source, security and licence review.

## 3. Mapping to the existing Brightdesk contracts

### Recognizer construction

The provider owns one immutable runtime/model configuration and a `RecognizerCapabilities` record populated only from an approved model-pack descriptor. It must declare:

- Exact model ID and model revision.
- Exact Sherpa wrapper/sys version (2.0.4).
- Actual recognition mode: `Streaming` only for an online model; `Utterance` for Whisper/Qwen offline models.
- Exact supported BCP 47 tags after registry/model mapping and Brightdesk evaluation.
- Input rate, mono channel count and F32 PCM expected by the shared recognition worker.
- Whether the selected model really supports language identification and code-switching.
- Offline execution only.

Do not populate `supported_languages` from a model card's headline language count. A declared language must be backed by the exact model's reviewed capability record; customer-visible verified status requires the existing human-review, lawful evaluation corpus, quality thresholds, platform and rights requirements.

### Session construction

Implement the core crate's private `RecognizerBackend` for the internal Sherpa provider. Its `create_session` method must:

1. Validate the approved model descriptor and requested `RecognitionMode`.
2. Validate an explicit language against the model's reviewed BCP 47 list. Never silently replace an explicit user selection with a detected language.
3. Construct a new per-session Sherpa stream and session state. Do not share an `OnlineStream` or `OfflineStream` between dictation sessions.
4. Apply a resource budget before accepting audio: maximum session/utterance samples, maximum duration, bounded result/segment count and model memory reservation.
5. Return a `LocalRecognitionSession` that implements `push_audio`, `finish` and idempotent `cancel`.

Sherpa work runs on the existing recognition worker thread, never in the microphone callback or Electron renderer/main event loop. The worker already resamples to mono F32 at the recognizer-request sample rate and enforces the 4 MiB maximum borrowed PCM chunk. Do not add a second hidden resampler in the provider.

### Transcript conversion

Map Sherpa text to `TranscriptSegment` without rewriting, translating, transliterating or normalising the recognised text. Preserve Unicode scripts, combining marks, right-to-left text, punctuation and spacing exactly as returned.

- For online results, maintain a stable segment identity/sequence for one logical hypothesis. A changed hypothesis is a new partial revision for that segment; `is_final` closes it. Do not append successive partial strings as if they were independent final sentences.
- Only map token timestamps when their units and origin have been verified for the exact runtime/model. The Brightdesk contract uses millisecond offsets from the session audio timeline. If offsets cannot be converted without guessing, omit them.
- If the provider does not provide confidence, do not invent a numeric confidence value.
- Whisper's 2.0.4 `OfflineRecognizerResult` exposes `lang` and `lang_probs`; `lang_probs` is empty unless the stream's `top_k_langs` option is set. Treat those fields as model metadata, not general language detection or a support guarantee. Use them only for `LanguageSelection::Automatic` when the model declares that capability and an evidence-based confidence threshold is met. They must never override `LanguageSelection::Selected`.

Map runtime failures to stable, content-free `RecognitionError` variants. Do not include file paths, native error strings, recognised text, model output JSON or audio content in logs or diagnostics.

## 4. Native streaming path

Use `OnlineRecognizer` and `OnlineStream` only for a model/configuration explicitly supported by the pinned v2.0.4 online API.

The expected lifecycle is:

1. Create one recognizer from the approved, locally verified model files.
2. Create one online stream for the dictation session.
3. On each bounded mono F32 worker chunk, call `accept_waveform(sample_rate, samples)`.
4. Drain decode work while `is_ready(stream)` is true by calling `decode(stream)`.
5. Read the current result and emit only when the hypothesis changes. Keep stable segment identity and revision state in the adapter.
6. When `is_endpoint(stream)` reports a completed utterance, finalise that utterance and reset the stream using the documented API. Do not treat an unchanged interim hypothesis as a new transcript event.
7. On normal stop, call `input_finished()`, drain all remaining ready work, emit the final result once, and close the session.
8. On cancel or fatal failure, stop accepting input, discard provisional output, close the stream and release transient buffers.

### Phrase endpointing is not automatic session timeout

Sherpa's `is_endpoint(stream)` is an utterance/phrase boundary. The adapter finalises that phrase and resets the online stream so the same dictation session can continue. It must **not** map every `is_endpoint` result to `RecognitionSessionEvent::AutomaticTimeout`; doing so would stop dictation at the end of each sentence.

The provider-neutral `poll_event()` hook added in draft PR #44 is reserved for a terminal whole-session event. The current Sherpa design does not identify a native online API event equivalent to Microsoft's `TimeoutExceeded`. Until an exact upstream behavior is confirmed, the Sherpa adapter must not emit `AutomaticTimeout` based only on phrase endpointing or an invented number of silent seconds. Any separate VAD/session-idle policy needs a documented product decision, measured behavior and tests before it can emit the terminal event.

The offline/utterance path has no continuous stream event to reuse: a completed offline decode is a phrase/utterance result, not proof that a longer product dictation session has timed out. Keep that distinction explicit.

The exact method signatures and endpoint behaviour must be checked against the immutable v2.0.4 source in the [candidate audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md) and covered by tests. Do not infer online support from the existence of an offline example or model card.

### Streaming punctuation preservation

Sherpa-ONNX 2.0.4 adds the per-stream runtime option `keep_leading_punct`. Upstream changed `OnlineRecognizer::GetResult` to skip leading-punctuation removal when the option is non-zero. This addresses segment concatenation after endpoint `Reset()`, where leading marks may represent punctuation emitted at the end of the previous sentence. The default remains unchanged, and upstream states that stream options survive `Reset()`.

The safe Rust wrapper exposes `OnlineStream::set_option(&str, &str)` in both v2.0.3 and v2.0.4. For the Brightdesk streaming adapter, use the fixed literal pair `("keep_leading_punct", "1")` on each newly-created stream only when the Brightdesk transcript joiner needs the model's leading marks preserved. Verify behavior with a transcript fixture spanning multiple endpoints and resets. Do not use the generic setter with untrusted caller-provided strings: the wrapper uses `CString::new(...).unwrap()`, which panics for interior NUL bytes. Keep the setting in the provider's fixed configuration rather than product-specific free-form options.

The option preserves model output; it does not implement Brightdesk's punctuation command grammar or guarantee natural punctuation for every language/model.

## 5. Offline/utterance path

Use `OfflineRecognizer` only for a model declared as `RecognitionMode::Utterance` or `Batch`.

The Rust API accepts waveform samples into an `OfflineStream`, then performs recognition with `decode` and returns an `OfflineRecognizerResult`. This produces a completed result, not true live partial text.

For the first `tiny.en` evaluation prototype:

- Accumulate only within an explicit maximum utterance/session duration and sample budget. A per-chunk limit is not a total-session memory bound.
- Do not repeatedly decode the whole growing prefix and label it streaming. If repeated offline decoding is evaluated later, declare it separately as experimental VAD-assisted partial output and measure CPU, latency and repeated-inference cost.
- Do not buffer an unbounded dictation session in native memory. Either impose a measured maximum duration or implement an independently verified VAD/utterance segmentation path with bounded per-utterance streams.
- Emit no partial transcript for this final-only model. On `finish`, decode once, return a final segment, and clear/release the native stream.
- If the configured sample/duration limit is exceeded, fail with a typed resource-limit result or finalise a completed utterance according to a tested segmentation policy. Never silently drop speech.

The official Whisper `tiny.en` model is English-only. It is a controlled initial evaluation baseline, not a substitute for Australian-English acceptance and not a broad language-support promise.

## 6. Cancellation, memory and concurrency

- One session owns one recognizer stream. Do not call `decode`, `reset`, `finish` or `cancel` concurrently on that stream.
- Only the recognition worker mutates the stream/session. Capture callback state is independent.
- Cancellation is idempotent, stops further provider input and releases native session state. The implementation must not panic because the core wrapper invokes `cancel` automatically when an active session is dropped.
- Bound both model-owned audio accumulation and transcript/segment output. The 4 MiB `AudioChunk` limit applies to one borrowed chunk, not the total utterance.
- Clear Brightdesk-owned PCM scratch and provisional transcript state on cancel/failure. Do not retain a transcript history.
- Model loading must be explicit and local. Do not download models, libraries, tokenizers or runtime files during application startup or ordinary dictation.
- Keep model load, inference and shutdown off the microphone callback and Electron UI thread.

## 7. Native build and offline admission

Do not add `sherpa-onnx` to Cargo.toml until all of the following are ready:

1. Review wrapper and sys manifests at exact v2.0.4 tag and resolve the full transitive/build dependency graph.
2. Decide whether static or shared linkage is preferable after comparing package size, native closure, load behavior and installer integration on Windows, macOS and Linux. The wrapper defaults to static; this is not an automatic Brightdesk decision.
3. Acquire only the exact target archives through controlled engineering intake and independently SHA-256 every archive.
4. Inventory extracted native files, symlinks, dynamic dependencies and licences/notices. GitHub release asset digest metadata is a reference until independently recalculated.
5. Use a fresh isolated `CARGO_TARGET_DIR`; the upstream build script may use a cached archive before consulting `SHERPA_ONNX_ARCHIVE_DIR`.
6. Set the pre-provisioned archive input and block outbound network for the entire build. `CARGO_NET_OFFLINE=true` alone is insufficient because the build script can use `ureq` directly.
7. Generate Cargo.lock with the pinned Rust 1.100.1 toolchain. Never hand-edit or infer lockfile entries.
8. Repeat the locked build and native-load test for every supported target/architecture and prove the packaged application works with networking disabled.

Do not reuse the v2.0.1 native archive manifest or verifier for v2.0.4. A separate twelve-record static/shared v2.0.4 metadata manifest and version-specific verifier with 20 regression tests are now present; see [the verification guide](SHERPA-ONNX-2.0.4-NATIVE-ARCHIVE-VERIFICATION.md). The records still contain upstream GitHub release digest metadata only. Before archive consumption, acquire the actual bytes through controlled intake, independently hash them, inventory extracted contents/notices, and complete the licence/security gates.

### Windows ARM64 static-link compatibility

The v2.0.4 upstream Windows ARM64 release process selects MSVC 14.44 (v143) and runs a Rust probe against the extracted static release archive, referencing the offline recognizer so the test pulls in the C++ core. This addresses the documented v2.0.3 archive issue where MSVC 14.44/14.51 could fail unresolved `__std_*` STL helper symbols because the archive was built with MSVC 14.52.

This is a strong upstream compatibility improvement, but it is not a Brightdesk platform pass. The Brightdesk acceptance gate must repeat the archive-extraction + Rust link/run probe with the pinned Brightdesk Rust 1.100.1 toolchain and the supported MSVC toolset on a Windows ARM64 environment. Do not rely solely on a Rust version probe or a successful library build without the actual recognizer being linked.

## 8. Model/resource admission

The runtime library, model weights, tokenizer, conversion/export scripts and training dataset are separate review items. Before a model pack can be marked approved for local delivery, record:

- Immutable source revision and exact file list.
- Independently verified SHA-256 and byte size for every file.
- Model and training-data licence/redistribution rights and required notices.
- Conversion-tool version, inputs, commands, build environment and output digests.
- Exact Sherpa runtime compatibility and recognition mode.
- BCP 47 mapping, supported locales, scripts and known limitations.
- Minimum RAM, storage, CPU/accelerator requirement and observed load/inference latency.
- Offline installation/runtime proof and human-reviewed accuracy evidence.

No model in the current catalogue is approved for first-install automatic selection. Keep the candidate packs disabled until legal, technical, platform and language-quality gates all pass.

## 9. Required tests before the provider is enabled

- Capability/request validation rejects unsupported mode, language, sample rate, channel count, sample format and code-switching requests.
- Explicit language selection is never overridden by model-detected metadata.
- Online streaming produces stable partial revisions, one final per segment, correct endpoint/reset handling and no duplicate finals.
- Offline recognition produces final-only output and rejects sessions exceeding the configured total duration/sample budget.
- Cancellation and drop close the native stream exactly once and release model/session buffers.
- Missing/corrupt model files, invalid config, load failure, decode failure and resource exhaustion map to content-free typed errors.
- Native-script, RTL, combining-mark and punctuation text is passed through unchanged.
- No raw audio, transcript, model path or native backend details appear in logs or telemetry.
- Build, model load and inference are proven with outbound networking disabled.
- Benchmark native streaming latency separately from offline end-of-utterance latency, plus real-time factor, CPU/RAM, model load and audio dropouts.

## 10. Delivery status

This is a v2.0.4 integration design only. The Sherpa crate is not in the workspace, Cargo.lock has no Sherpa dependency, no native archive has been independently admitted, and no model weights are committed. The provider module, streaming/utterance adapters, offline archive intake, runtime tests, model evaluation and microphone-to-transcript path remain unimplemented. Do not describe Brightdesk dictation as working or customer-ready until the matching tests and platform evidence exist.

## Sources and version-specific references

- [Sherpa-ONNX v2.0.4 release and source audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md)
- [v2.0.4 Rust wrapper manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/Cargo.toml)
- [v2.0.4 Rust sys manifest](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx-sys/Cargo.toml)
- [v2.0.4 Rust offline recognizer source](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/src/offline_asr.rs)
- [v2.0.4 Rust online recognizer source](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs)
- [v2.0.4 Rust sys build script](https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.4/sherpa-onnx/rust/sherpa-onnx-sys/build.rs)
- [Brightdesk provider-neutral contract](RECOGNITION-CONTRACT.md)
- [Brightdesk bounded recognition worker](RECOGNITION-WORKER.md)
