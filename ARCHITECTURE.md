# Architecture

**Status:** owner-approved direction for shared, local-first dictation; implementation and platform verification are in progress.

## Goal

Build one shared voice engine that provides speech-to-text dictation to the ten approved Brightdesk products: Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do, and Workspace.

Brightdesk-Voice is engineering infrastructure, not a customer product of its own. The first target is local dictation, not voice conversion, a remote voice assistant, or cloud transcription.

## Separate local audio-to-audio conversion track

An additional, optional RVC voice-conversion capability is being specified as a separate subsystem. The dictation pipeline below remains speech-to-text. Conversion transforms input audio into output audio and must not implement `LocalRecognizer`, emit transcript segments, or change dictation lifecycle and event semantics.

The conversion subsystem requires its own provider-neutral contract, explicit input and output device graph, bounded duplex buffers, user-selected local model admission, model and source-voice rights metadata, trusted native-host commands, and independent product controls. It must remain on-device, user-initiated, visible while active, cancellable, and free of network access or automatic recording. It is not a new Brightdesk product.

The reviewed source candidate is `MosRat/vocal-fast-rs` v0.4.1 at exact commit `5ffc3637f27af1cf74f57394a81a1096106adc48`, whose source code is MIT-licensed. This is a candidate only: the code licence does not cover external model weights, and its CPU backend requires a provisioned standalone oneDNN SDK. Its default model-import feature must not be enabled. The archived, unlicensed Storytold project remains excluded.

No RVC runtime, model weights, conversion service, IPC commands or product controls are implemented by this architecture note. See [the local voice-conversion adoption and integration plan](docs/VOICE-CONVERSION-ADOPTION.md) for dependency, licensing, security, native-build and ten-product acceptance gates. Do not mix this work into the ASR crates or claim it works until actual local conversion and platform testing pass.


## Dictation pipeline

1. **Product adapter:** a Brightdesk product requests dictation, provides the active insertion target, and receives transcript updates.
2. **Control plane:** owns explicit start/stop/cancel, device selection, microphone permission state, lifecycle, and typed errors.
3. **Device adapter:** enumerates input devices and opens the selected microphone using the appropriate operating-system backend.
4. **Capture boundary:** converts supported hardware sample formats into a bounded, documented PCM representation and writes into preallocated buffers.
5. **Audio preparation:** performs channel conversion, resampling, and bounded framing required by the chosen recognition model.
6. **Speech activity and endpointing:** determines when speech begins and when a phrase is complete; silence must not be turned into invented words.
7. **Local recognizer:** runs on-device speech-to-text and returns partial and final results through a provider-neutral interface.
8. **Text boundary:** applies only documented transcript formatting and language/dictionary assistance. The product remains responsible for inserting text into the correct document or field.
9. **Language and locale layer:** selects or detects language, model capability, script, locale formatting, and language resources. It preserves the user's native script and returns confidence/uncertainty metadata.
10. **Measurement boundary:** records latency, resource use, device errors, buffer overflows, and recognition timing, never audio or dictated text.

The capture and audio-device layers must continue to work without a recognition model loaded. A recognition provider must not own microphone access or product UI state.

## Engineering dependency direction

The implementation is allowed to use the dependencies and native components needed for reliable dictation. Do not preserve a dependency-free constraint at the expense of a working feature.

Current prototype direction:

- **CPAL 0.18.2** for cross-platform device enumeration and audio capture. Its default native backends cover WASAPI on Windows, CoreAudio on macOS, and ALSA on Linux. Optional backends must be enabled only for a demonstrated requirement.
- **Sherpa-ONNX 2.0.3 candidate** for on-device ASR through its Rust API. Its source, API, native archive metadata and build-script download behavior are reviewed in [the v2.0.3 candidate audit](docs/SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md). It is not yet admitted: the wrapper defaults to static linking, and its build script can download native archives unless the build is explicitly provisioned and network-isolated.
- **Brightdesk-owned bounded buffers** for communication between audio callbacks and worker threads. Do not copy an unbounded-channel pattern from a demonstration into production capture code.

The prototype dependency choices still require an exact lockfile, complete transitive dependency review, native artifact hashes, legal notices, security checks, reproducible builds, and platform verification. The current CI runner problem means a manifest or code change must not be described as compiled or tested until a real check completes.

## Audio callback rules

Audio callbacks must be short and predictable. They must not perform file or network I/O, allocate memory, wait on blocking locks, invoke model inference, or write audio content to logs. Communication with worker threads must use bounded buffers with explicit overflow and underflow behavior. Queues must never grow without limit.

The original `BoundedSampleBuffer` prototype uses non-blocking try-lock operations; it is not lock-free, and its real-time suitability must be measured. A separate `SpscSampleBuffer` provides a mutex-free atomic ring with a unique producer and consumer endpoint. The provider-neutral `CaptureSession` now defines paused stream construction, explicit start, stop/cancel/drop cleanup, PCM ingestion, and content-free stream-health reporting. Twenty fake-backend tests cover its lifecycle, terminal-state handling and error behavior. These boundaries are ready for a CPAL adapter, but no physical microphone is opened yet; callback duration, atomic behavior and dropout rate still require target-hardware measurement.


A bounded `RecognitionWorker` now owns the SPSC consumer on a separate worker thread. It drains one fixed-size block per call, preserves resampler state across blocks, converts to the validated recognizer request's mono f32 sample rate, and passes borrowed chunks to the local-recognition session. It preallocates bounded scratch buffers and never runs inference in the callback. The caller must stop capture before worker finalisation so the ring can be drained safely. See [the recognition worker contract](docs/RECOGNITION-WORKER.md). Seven recognition-worker integration tests and seven worker unit tests cover the bridge, bounded output checks, transcript passthrough, scratch clearing and resampler-history cleanup. A higher-level `DictationSession` now owns capture and recognition together, releasing capture before worker finish/cancel and preserving transcript when pause reports an error; eight fake-backend tests cover this lifecycle, including duplicate-start safety. These are provider-neutral tests only: no real recognizer or physical microphone is connected. See [the dictation session contract](docs/DICTATION-SESSION.md).

## Recognition and model resources

The ASR interface must define:
- Supported sample rate, channel count, and PCM representation.
- Model identity, version, expected file set, and required language.
- Partial and final transcript semantics.
- Endpointing, cancellation, reset, and shutdown behavior.
- Model load errors, corrupt/missing-file errors, and memory/resource limits.
- Timing and result metadata without storing speech content.

Model code, model weights, training data, and language resources are separate licensing and provenance items. A model must not be bundled or offered for download until its chain of rights, exact source revision, integrity hash, use restrictions, notices, and redistribution conditions are documented. Deliver approved resources through the Brightdesk-controlled language-resource process. Do not download arbitrary models directly from third-party hosts at runtime.

## Multilingual language and locale architecture

Multilingual support is a core requirement, not an optional later add-on. The goal is the widest practical coverage of the world's spoken languages, including regional varieties and languages that are commonly under-served by speech-recognition models. An English-only recognizer may be used as a benchmark, but must never be the only model in the engine.

The recognizer contract must accept and return:
- BCP 47 language and locale tags, including script and region where useful.
- A user-selected language, an optional automatic-detection result, and detection confidence.
- The model's exact language/dialect capability metadata.
- Native-script transcript text without forced transliteration or translation.
- Segment-level language metadata where code-switching is supported.
- Explicit capability and limitation information so the UI never promises unsupported coverage.

Automatic detection must be confidence-aware. A user-selected language takes precedence; detection must not silently override it. If the language is uncertain, preserve the selection or ask the user rather than guessing.

The text pipeline must preserve RTL order, combining marks, diacritics, tone marks, and script-specific orthography. Punctuation, capitalization, spacing, dates, numbers, decimal separators, quotation marks, and cursor movement must follow locale-specific rules rather than English defaults. Code-switching between languages must be evaluated per model and must not silently translate or transliterate the user's words.

Use multiple approved models or language packs behind one stable engine API. Select a model using explicit user preference, language/locale capability, measured quality, model rights, and device resources. Do not hard-code a single model or language list into product code.

Maintain the detailed language inventory, coverage levels, and acceptance criteria in [docs/LANGUAGE-COVERAGE.md](docs/LANGUAGE-COVERAGE.md). Each language/locale/mode/platform must be separately verified with representative speakers and lawful test data. "Model lists this language" is not sufficient evidence of support.

Sign languages are full languages but cannot be recognised by a microphone-only speech pipeline. They require a separate camera-based visual-language project with its own consent, privacy, dataset-rights, and human-evaluation design; do not claim sign-language coverage as speech dictation.

## Provider-neutral local recognition contract

The `brightdesk-voice-core` crate defines the boundary between prepared PCM chunks and a local recognition provider. It separates model capabilities and session lifecycle from microphone/device code and product UI. Its public API validates requests against declared model capabilities before a session starts; the raw backend hook remains crate-private.

The contract structurally parses regular BCP 47 tags without collapsing specific languages into macrolanguages. Explicit user language selection has priority over automatic detection; detection is accepted only when the selected model supports language identification and the confidence threshold is met. Otherwise the result requires user selection or correction.

Audio chunks are borrowed, not retained, and are rejected when empty, malformed, misaligned to channel frames, non-finite, or larger than 4 MiB. Transcript segments retain Unicode text, partial/final state, and optional language/timing metadata without translation or forced normalization. Active sessions cancel on drop, finalisation errors trigger one cleanup call, and cancellation is idempotent.

A feature-gated `testing::NoopRecognizer` exercises this interface without model weights, sample retention, or transcript output. There are 31 written core unit tests and seven no-op integration tests. These tests remain unverified until the pinned private Rust workflow executes. This crate is a contract, not a recognizer: it does not capture audio, load model weights, or perform inference. See [RECOGNITION-CONTRACT.md](docs/RECOGNITION-CONTRACT.md) and [ADR 0004](docs/DECISIONS/0004-provider-neutral-local-recognition-contract.md).

## Separate local voice conversion

Voice conversion is an audio-to-audio feature and must never reuse the speech-to-text recognizer or transcript event schema. Draft PR #68 adds a separate versioned conversion bridge and an opt-in `rvc-cpu` native-host feature pinned to the reviewed upstream Rust runtime. The optional feature uses a local duplex input/output stream and a bounded worker session; the default native-host build remains fail-closed. Upstream model-import/network features are disabled, and the model directory is supplied only by the trusted Electron main process. The renderer receives opaque model identifiers and lifecycle/performance metadata, never local paths or PCM.

The integration remains draft and unverified for production. A trusted model catalogue with model licence and source-voice consent checks must populate the approved model-ID set before conversion can start. No model weights are included. The CPU feature must pass exact-head Linux compilation/tests/Clippy first, followed by model-backed hardware acceptance and separate Windows/macOS packaging and permission checks. Each of the ten products must then add its own visible user-initiated controls and device selection before enabling conversion.

## Product integration

The shared renderer-facing command/event contract and text-target safety rules are specified in [the version-1 product dictation API](docs/DICTATION-PRODUCT-API.md). This is a design contract only; the TypeScript definitions, trusted Electron host/preload bridge, native binding, and product adapters remain to be implemented.

Each of the ten products will use the same shared engine contract. Product-specific UI controls:
- Whether dictation is available in the current field or editor.
- User-initiated start and stop.
- A visible microphone-active state and permission explanation.
- Insertion of partial/final text into the active location.
- Handling of cancel, focus loss, device loss, and error states.

The engine must not independently inspect product documents, persist transcripts, or send text to another service. No extra customer product is created.

## Lifecycle contract

The implementation must support device enumeration and selection, capture start and stop, idempotent cancellation and shutdown, device removal and reconnection, default-device changes, and clear errors when a device becomes unavailable. A failed device must not leave a background stream running indefinitely.

Microphone permission denial, device busy, unsupported formats, no input device, recognizer initialization failure, model corruption, and worker shutdown must all return typed errors. Stop/cancel must release the stream and discard transient buffered audio.

## Privacy boundaries

- Dictation is explicit and visible; no always-on microphone.
- Audio is transient and in memory by default; no recording or persistence by default.
- No cloud inference or third-party voice API.
- No network path in the capture or recognition loop.
- Audio, transcripts, embeddings, voice samples, and document content must never be sent to Brightdesk-AI or another remote service.
- Logs may contain necessary device/timing/error metadata only, never captured audio or dictated text.
- Any future recording feature requires a separate use-case, clear consent, retention controls, and owner approval.

## Platforms and verification

Windows, macOS, and Linux are required targets. Support is not claimed until the dependencies build, microphone permission and device lifecycle work, local recognition runs, shutdown is safe, and packaging/installer notices are verified on each platform. Missing evidence must be labelled unverified.

## Open engineering work

Exact Cargo lockfile and native artifact checksums; streaming model and model-rights selection; resampling strategy; buffer/latency budgets; VAD/endpointing; implementation of the version-1 product bridge and first product adapter; hardware benchmarks; model-resource packaging; installer/legal notices; and separate Windows, macOS, and Linux acceptance evidence.
