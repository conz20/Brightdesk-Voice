# Brightdesk-Voice

**Role:** shared voice and dictation engine for the Brightdesk ecosystem  
**Status:** active engineering; local dictation implementation in progress  
**Release status:** not yet approved for customer release  
**Product status:** shared infrastructure, not an eleventh Brightdesk product

Brightdesk-Voice is the shared speech foundation for the ten approved Brightdesk products. Its first customer-facing capability is **local speech-to-text dictation**: capture speech from a microphone, transcribe it on the device, and return text to the product the person is using.

The owner has authorised the work needed to make dictation functional, including the required Rust crates, native libraries, runtime components, model-resource work, documentation, and updates to the main branch. The project must not be kept artificially dependency-free.

## Brightdesk ecosystem

Brightdesk-Voice is shared engineering infrastructure. It is intended to provide one maintained dictation engine to:

1. Pages
2. Sheets
3. Decks
4. Notes
5. Database
6. Forms
7. Lists
8. Planner
9. To Do
10. Workspace

These remain the only ten customer products. Voice is not a separate customer product or product tile. Each product will integrate the shared engine through a documented adapter and its own user interface.

## Dictation goals

- Microphone and input-device discovery on Windows, macOS, and Linux.
- Explicit start, stop, cancel, permission-denied, and device-loss handling.
- Bounded audio capture with safe callback behavior.
- Audio format conversion and resampling where required by the recognizer.
- Local speech recognition across a growing range of the world's spoken languages, including partial and final transcription results.
- Language and locale selection, confidence-aware language detection, dialect variants, and code-switching where the selected model supports them.
- Native-script output, right-to-left text, diacritics, and locale-specific punctuation and formatting.
- A clear path for punctuation, language resources, and Brightdesk dictionary support.
- An active coverage programme for lower-resource, indigenous, and regional languages; English must never be the only model or permanent priority.
- Text returned to the active product without silently sending it elsewhere.
- Offline recognition after the required runtime and approved language resources are installed.

Platform support is a target, not a claim of completion. Each operating system remains unverified until its build, microphone permissions, capture, recognition, shutdown, and packaging checks have passed.

## Privacy and operating boundaries

- Speech recognition runs locally. No cloud inference or third-party speech API is part of the dictation path.
- Microphone capture is user-initiated, visibly indicated, and stoppable at any time.
- Audio is transient and held in bounded memory by default. No background recording or automatic audio persistence.
- Audio, transcripts, voice samples, embeddings, and document content must not be uploaded to Brightdesk-AI or another remote service.
- No telemetry, analytics, advertising, crash reporting, customer accounts, subscriptions, or paid runtime services.
- Logs may contain necessary operational errors and timing/device metadata only; never captured audio or dictated text.
- Model and language resources are separate from code dependencies. They require their own provenance, licence, integrity, size, and redistribution checks and must use the Brightdesk-controlled resource process.
- Build-time package acquisition must be pinned, recorded, and reproducible. Runtime dictation must not fetch arbitrary executables, libraries, or models from third-party hosts.

## Dependencies and native components

Use the packages and platform libraries needed to deliver reliable dictation. Direct and transitive dependencies are permitted when they are pinned, documented, licence-checked, security-reviewed, and tested. Native SDKs and operating-system libraries may be included or provisioned when required.

Current engineering evaluation:

- **CPAL 0.18.2** — cross-platform audio device access and microphone capture.
- **Sherpa-ONNX 2.0.1** — local speech-recognition runtime with a Rust API. The first English model candidate is the official OpenAI Whisper `tiny.en` checkpoint, exported to ONNX through the pinned Sherpa tooling for utterance-level offline recognition.

These are the selected prototype integration direction, not a claim that the full application has been built or verified. The official Whisper `tiny.en` checkpoint is an English-only baseline, not the multilingual solution. Multilingual Whisper, Qwen3-ASR, and streaming multilingual model families are being evaluated for wider language coverage; each model and its weights need separate provenance, rights, quality, and offline-delivery checks. See [Multilingual language coverage](docs/LANGUAGE-COVERAGE.md).

## Repository documentation

- [Architecture](ARCHITECTURE.md)
- [Threat model](docs/THREAT-MODEL.md)
- [Dependency and licence policy](docs/DEPENDENCY-AND-LICENCE-POLICY.md)
- [Model and dependency provenance register](docs/MODEL-AND-DEPENDENCY-PROVENANCE.md)
- [Multilingual language coverage](docs/LANGUAGE-COVERAGE.md)
- [English microphone acceptance procedure](docs/ENGLISH-MICROPHONE-ACCEPTANCE.md)
- [Machine-readable language/model coverage](data/language-coverage.json)
- [Coverage catalogue schema](schemas/language-coverage.schema.json)
- [Roadmap](docs/ROADMAP.md)
- [Benchmarking method](docs/BENCHMARKING.md)
- [Audio buffer contract](docs/AUDIO-BUFFER-CONTRACT.md)
- [Recognition worker pipeline](docs/RECOGNITION-WORKER.md)
- [Coordinated dictation session](docs/DICTATION-SESSION.md)
- [CPAL 0.18.2 static candidate audit](docs/CPAL-0.18.2-CANDIDATE-AUDIT.md)
- [Provider-neutral recognition contract](docs/RECOGNITION-CONTRACT.md)
- [Architecture decision record — provider-neutral audio pipeline](docs/DECISIONS/0001-provider-neutral-audio-pipeline.md)
- [Architecture decision record — multilingual language catalogue and model adapters](docs/DECISIONS/0002-multilingual-language-catalogue-and-model-adapters.md)
- [Architecture decision record — do not adopt k4a-sys-temp](docs/DECISIONS/0003-do-not-adopt-k4a-sys-temp.md)
- [Contribution guide](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Repository licence decision](docs/LICENCE-DECISION.md)

## Dictation implementation tracking

The owner-approved implementation work is tracked in [issue #5 — shared local dictation runtime](https://github.com/conz20/Brightdesk-Voice/issues/5). This includes microphone capture, local ASR, model/resource rights, bounded streaming, and integration into the ten existing products.

## Current implementation and verification

The bounded audio-buffer prototype is on the [feature branch](https://github.com/conz20/Brightdesk-Voice/tree/feature/bounded-audio-buffer), with its work tracked in [draft PR #4](https://github.com/conz20/Brightdesk-Voice/pull/4). It is a preallocated fixed-capacity ring buffer for ordered `f32` samples, capped at 1,048,576 samples (4 MiB). Writes are all-or-nothing; callback-facing reads and writes use `Mutex::try_lock` and report contention rather than waiting. The implementation contains 31 written Rust unit tests covering capacity, FIFO ordering, wraparound, overflow, contention, poisoned locks, PCM conversion, and reference-queue comparisons.

Those 31 buffer tests have **not** been compiled or executed successfully. The mutex is not lock-free and its callback suitability has not been measured. The buffer stores samples only: it does not enumerate devices, capture a microphone, play audio, resample, or perform speech recognition. See the [buffer contract](docs/AUDIO-BUFFER-CONTRACT.md) and the [CPAL 0.18.2 static audit](docs/CPAL-0.18.2-CANDIDATE-AUDIT.md); CPAL 0.18.2 is the owner-approved implementation direction, but it is not yet in the Cargo workspace; the exact resolved dependency set, full licence/security review, and offline-build evidence remain gates.

### Callback-to-worker SPSC ring — draft PR #11

A separate `SpscSampleBuffer` is now available for the future capture callback and recognition worker. Splitting it creates one non-cloneable producer endpoint and one non-cloneable consumer endpoint. It stores PCM bit patterns in preallocated atomic slots, publishes complete writes with acquire/release ordering, and uses no mutex or per-operation heap allocation. It supports f32, signed 16-bit PCM, and interleaved-to-mono conversion.

This is a mutex-free transfer primitive, not a physical microphone implementation. It has not been connected to CPAL, benchmarked under real callback load, compiled, or test-run. Its single-producer/single-consumer ownership rule must be preserved.

### Capture lifecycle and callback ingestion — draft PR #11

The `capture` module now defines a backend-neutral microphone session boundary:

- `CaptureSession::open` validates sample rate/channel count, creates the SPSC buffer, and asks a platform backend to build a paused input stream.
- `start` explicitly starts the stream. `stop` pauses and releases it; `cancel` and dropping the session release it without retaining audio.
- The backend receives a unique `SpscProducer` and a shared content-free `CaptureHealth` handle. One worker receives the matching `SpscConsumer`.
- Callback helpers accept interleaved i16/f32 input only while capture is Running or RunningDegraded, downmix directly into the bounded ring, and reject inactive callbacks before publishing samples. Overflow rejects complete callback blocks and increments a content-free counter.
- Stream errors are normalized into distinct host, device, permission, busy, unsupported-configuration, invalidation and resource errors. Default-route changes and denied real-time scheduling are surfaced as degraded states rather than silently hidden.

Twenty-six fake-backend integration tests exercise this lifecycle and its error handling. They do not open a physical microphone. The actual CPAL adapter, native stream creation, system permission handling and hardware checks remain outstanding. The provider-neutral input-config selector now chooses only advertised F32 or I16 ranges; the CPAL adapter must map unsupported CPAL sample formats to no candidate and reject a device with no usable range.

### Sample-rate conversion — draft PR #11

A dependency-free streaming mono LinearResampler handles rate conversion with linear interpolation and a 128-bit integer phase accumulator. It preserves timing across consecutive chunks, completes the final interval on finish, and applies an eighth-order Butterworth low-pass filter before downsampling. Twenty integration tests cover rate ratios, chunk continuity, filter state, 12 kHz alias suppression for 48-to-16 kHz conversion, capacity errors, reset and finalization. This is still an initial conversion stage: its CPU cost, frequency response across supported rate pairs, and recognition quality have not been measured on target hardware.

### Capture-to-recognizer worker — draft PR #11

A new `RecognitionWorker` now bridges the SPSC consumer to the provider-neutral local recognizer contract. It runs outside the microphone callback, drains one bounded block at a time, resamples into the requested mono f32 format, and passes borrowed audio chunks through the recognizer's capability-validated session API. The worker fallibly preallocates bounded scratch buffers, clears each processed scratch block after hand-off, and does not store or log audio or transcript text. Consumed SPSC slots are cleared before reuse. Capture must be stopped before the worker is finished so it can drain the ring, flush the resampler tail, and finalize the session.

Seven integration tests and seven worker-module unit tests exercise ring drainage, resampler continuity, shutdown, empty polling, output-size limits, cancellation, queued-ring clearing, temporary audio-scratch cleanup, resampler-history clearing, and unchanged native-script partial/final transcript passthrough. They verify plumbing only: the no-op recognizer stores no samples and emits no transcript. The worker does not create its own thread, open a microphone, or perform real speech recognition. See the [recognition worker contract](docs/RECOGNITION-WORKER.md).

### Coordinated dictation session — draft PR #11

A new `DictationSession` owns the backend-neutral capture session and recognition worker together. It opens capture paused, validates and prepares the recognizer, then starts the microphone only when requested. It only accepts audio-processing calls while capture is running. On finish it releases capture before draining the remaining ring and finalizing recognition. On cancellation or fatal device errors it releases the producer before clearing queued samples. Transcript segments are returned unchanged; a pause error is included alongside the final transcript instead of discarding it.

Nine fake-backend integration tests cover start/finish ordering, calls before start, cancellation and ring clearing, failed capture start, unsupported recognizer formats, fatal device errors, transcript preservation when pause reports an error, duplicate-start safety, and finishing after a fatal capture error while preserving queued transcripts. This is lifecycle orchestration only; no CPAL backend or physical microphone is connected. See the [dictation session contract](docs/DICTATION-SESSION.md).

### Device discovery and PCM ingestion — draft PR #11

The audio crate now includes a provider-neutral device catalogue and a fail-closed capability-probe builder. Confirmed lack of a direction is distinct from a failed query: permission denial, device removal, busy-device and host/backend errors invalidate the complete discovery snapshot rather than being reported as a device with no microphone or speaker. Explicit device selection never silently falls back.

The existing bounded buffer has 31 written unit tests for capacity, PCM conversion and downmixing. The device catalogue and fail-closed probe builder have 17 catalogue tests and six discovery tests. The streaming resampler has 20 integration tests. The SPSC ring has 12 tests: ten integration tests plus two internal regressions for sequence-counter wrap and clearing consumed slots. The capture lifecycle and callback-ingestion boundary has 27 tests: 26 fake-backend integration tests plus one unit test for saturating Xrun-counter behavior. The integration tests cover startup, fatal callbacks during startup, stop/cancel/drop, terminal-state safety, PCM delivery, error handling, buffer limits, non-fatal Xrun reporting, fatal InvalidInput classification, and play-start failure handling. **All 144 audio-crate tests are written but have not yet been compiled or executed successfully.** They include three Xrun regressions, one InvalidInput regression, eight input-configuration selection tests, 14 recognition-worker tests and nine coordinated dictation-session tests. The separate core contract has 38 written tests, making 182 written Rust tests across the workspace. These tests verify plumbing and lifecycle boundaries, not real speech recognition.

This remains backend-neutral work: it does not yet call CPAL, enumerate physical hardware, or start a microphone. CPAL 0.18.2 remains gated on its exact lockfile, dependency/licence/security review, reproducible offline build, and per-platform tests. See the [device-discovery contract](docs/DEVICE-CATALOG-CONTRACT.md) and [capture boundary](docs/AUDIO-DEVICE-DISCOVERY.md).

The provider-neutral selector in `device.rs` now chooses only advertised F32/I16 input ranges: 48 kHz first, then 44.1 kHz, then the lowest advertised minimum rate; F32 wins format ties and mono wins channel-count ties. Eight regression tests cover the rate/format/fallback policy. This prepares the CPAL adapter but does not enumerate devices or open a microphone.

The Rust foundation workflow targets only the approved private self-hosted macOS ARM64 runner and uses a non-mutating `cargo fmt --all -- --check` formatting gate. The latest exact-head run [43402981929](https://github.com/conz20/Brightdesk-Voice/actions/runs/43402981929) has a queued job with no runner assigned and no steps started. No checkout, formatting, compilation, test, or Clippy step has started. The owner-confirmed blocker is recorded in [runner investigation #3](https://github.com/conz20/Brightdesk-Voice/issues/3).

## Provider-neutral local recognition contract

The `brightdesk-voice-core` crate defines the shared boundary between prepared PCM audio and a future on-device speech-recognition model. It records model capabilities, BCP 47 language tags, explicit language preference, confidence-aware detection, accepted PCM formats, partial/final Unicode transcript segments, cancellation, and typed errors. It rejects remote-only recognizers and imposes a 4 MiB maximum per borrowed PCM chunk.

The contract also includes a feature-gated `testing::NoopRecognizer`. It counts accepted chunks and frames without storing audio, loading weights, or emitting transcript text. This allows the pipeline boundary to be tested without a speech model. The design and limitations are recorded in [RECOGNITION-CONTRACT.md](docs/RECOGNITION-CONTRACT.md) and [ADR 0004](docs/DECISIONS/0004-provider-neutral-local-recognition-contract.md).

There are **31 written core unit tests and seven no-op integration tests (38 total)**. They have not yet been compiled or run successfully. The crate defines an interface only: it does not capture microphone audio, load model weights, or perform speech recognition.

## Engineering sequence

1. Verify the bounded audio buffer and provider-neutral recognition contract with the pinned Rust toolchain.
2. Complete CPAL 0.18.2 dependency and licence review before adoption.
3. Implement device enumeration and bounded microphone capture.
4. Add an approved local recognition runtime and controlled model-resource layout.
5. Complete multilingual quality evaluation, transcription lifecycle, punctuation, dictionaries, and offline language-resource support.
6. Integrate the shared engine with the ten Brightdesk products.
7. Verify privacy, performance, dependency notices, installers, and behavior on Windows, macOS, and Linux.

No customer release or cross-platform support claim is made until its evidence is available.


## Multilingual language catalogue and discovery data

The repository now includes three separate, source-attributed research resources:

- [Machine-readable recognition coverage catalogue](data/language-coverage.json) and [JSON Schema](schemas/language-coverage.schema.json).
- [Common Voice locale inventory](data/speech-corpus-inventory.json), with corpus metadata only and no audio or transcripts.
- [Focused Glottolog global discovery inventory](data/global-language-inventory.json), its [method and limitations](docs/GLOBAL-LANGUAGE-INVENTORY.md), and the [full Glottolog 5.4 snapshot index](data/glottolog-languoid-inventory.json).

The in-progress BCP 47 catalogue contains 363 distinct tags: 101 have model-language claims and 262 remain awaiting model evaluation. The Common Voice source inventory contains 340 distinct locale identifiers across its scripted and spontaneous releases. Their display labels are sourced from Unicode CLDR and the IANA registry; a name or model claim is not evidence of recognition quality.

The focused Glottolog inventory contains 7,685 source-classified Spoken L1 Language records and 228 Sign Language records. The full snapshot contains 27,275 Glottolog languoid records; the focused inventory is a projection of that same source, so the counts overlap and must not be added together. These are discovery references, not an exhaustive census and not a claim that Brightdesk recognises those languages. Sign languages remain a separate modality from microphone dictation.

The inventory can be refreshed only through explicit repository-maintenance commands. Customer software does not download language catalogues, corpus media, or external language data at runtime.

## Model-pack integrity and trust

Optional local model packs now have a documented [manifest contract](docs/MODEL-PACK-MANIFEST.md), [example metadata](data/model-pack.example.json), [manifest schema](schemas/model-pack-manifest.schema.json), [trusted Ed25519 keyring schema](schemas/model-pack-trusted-keyring.schema.json), and [validator](scripts/validate-model-pack.mjs).

The validator checks safe relative paths, artifact sizes and SHA-256 hashes, symlink/path-escape protections, language claims, provenance, licence gates, and detached Ed25519 signatures against an explicitly trusted keyring. Model packs remain optional and disabled by default. The example is metadata only: no model weights or speech recordings are included, and manifest URLs are evidence references rather than runtime download instructions.

## Offline ASR research and native archive verification

The pinned [Sherpa-ONNX 2.0.1 candidate audit](docs/SHERPA-ONNX-2.0.1-CANDIDATE-AUDIT.md), [Rust integration design](docs/SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md), and [offline model evaluation](docs/ASR-MODEL-CANDIDATE-EVALUATION.md) document the proposed local recognition direction and its limitations. The [native archive verification guide](docs/SHERPA-NATIVE-ARCHIVE-VERIFICATION.md), [reviewed archive metadata](data/sherpa-onnx-2.0.1-native-archives.json), and [verification script](scripts/verify-sherpa-native-archive.mjs) provide a fail-closed check for pre-provisioned archives.

No Sherpa native archive binaries or speech-model weights have been committed. The native verifier checks a supplied local archive against the recorded target, size and SHA-256; it does not download anything. The Sherpa Rust API and model candidates are engineering research, not an implemented speech-recognition runtime.

## Main-branch consolidation — 13 November 2026

The shared audio buffer, provider-neutral recognition contract, backend-neutral capture/device lifecycle, resampler, worker, coordinated dictation session, and subsequent capture/SPSC/speaking-rate fixes are now present on `main`. The multilingual inventories, Glottolog snapshot tooling, model-pack manifest and signature validation, Sherpa candidate research, and native-archive verifier are also included.

The Rust foundation workflow and the Node.js catalogue/model-pack tests are configured for the approved private macOS ARM64 runner. Node.js is pinned to 24.22.2 and Rust to 1.99.1. **The code is not yet verified by a successful exact-head CI run.** The Rust workspace tests and Clippy must complete, and the Node.js validators/tests must complete, before treating this work as verified. No physical-microphone, real-model inference, language-accuracy, or cross-platform acceptance result is claimed.

Useful local checks, using the pinned Node.js and Rust toolchains:

```bash
npm run check
cargo fmt --all -- --check
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```
