# Architecture

**Status:** owner-approved direction for shared, local-first dictation; implementation and platform verification are in progress.

## Goal

Build one shared voice engine that provides speech-to-text dictation to the ten approved Brightdesk products: Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do, and Workspace.

Brightdesk-Voice is engineering infrastructure, not a customer product of its own. The first target is local dictation, not voice conversion, a remote voice assistant, or cloud transcription.

## Dictation pipeline

1. **Product adapter:** a Brightdesk product requests dictation, provides the active insertion target, and receives transcript updates.
2. **Control plane:** owns explicit start/stop/cancel, device selection, microphone permission state, lifecycle, and typed errors.
3. **Device adapter:** enumerates input devices and opens the selected microphone using the appropriate operating-system backend.
4. **Capture boundary:** converts supported hardware sample formats into a bounded, documented PCM representation and writes into preallocated buffers.
5. **Audio preparation:** performs channel conversion, resampling, and bounded framing required by the chosen recognition model.
6. **Speech activity and endpointing:** determines when speech begins and when a phrase is complete; silence must not be turned into invented words.
7. **Local recognizer:** runs on-device speech-to-text and returns partial and final results through a provider-neutral interface.
8. **Text boundary:** applies only documented transcript formatting and language/dictionary assistance. The product remains responsible for inserting text into the correct document or field.
9. **Measurement boundary:** records latency, resource use, device errors, buffer overflows, and recognition timing, never audio or dictated text.

The capture and audio-device layers must continue to work without a recognition model loaded. A recognition provider must not own microphone access or product UI state.

## Engineering dependency direction

The implementation is allowed to use the dependencies and native components needed for reliable dictation. Do not preserve a dependency-free constraint at the expense of a working feature.

Current prototype direction:

- **CPAL 0.18.2** for cross-platform device enumeration and audio capture. Its default native backends cover WASAPI on Windows, CoreAudio on macOS, and ALSA on Linux. Optional backends must be enabled only for a demonstrated requirement.
- **Sherpa-ONNX 2.0.1** for on-device ASR through its Rust API. Its API includes online/streaming and offline recognizers. The Rust crate's default build downloads a version-matched native library archive from the project's versioned GitHub release unless an approved local library/archive directory is supplied.
- **Brightdesk-owned bounded buffers** for communication between audio callbacks and worker threads. Do not copy an unbounded-channel pattern from a demonstration into production capture code.

The prototype dependency choices still require an exact lockfile, complete transitive dependency review, native artifact hashes, legal notices, security checks, reproducible builds, and platform verification. The current CI runner problem means a manifest or code change must not be described as compiled or tested until a real check completes.

## Audio callback rules

Audio callbacks must be short and predictable. They must not perform file or network I/O, allocate memory, wait on blocking locks, invoke model inference, or write audio content to logs. Communication with worker threads must use bounded buffers with explicit overflow and underflow behavior. Queues must never grow without limit.

The existing bounded-buffer prototype uses non-blocking try-lock operations; it is not lock-free. Its real-time suitability must be measured under representative load. Callback work should avoid per-callback allocation and must not block on recognition.

## Recognition and model resources

The ASR interface must define:
- Supported sample rate, channel count, and PCM representation.
- Model identity, version, expected file set, and required language.
- Partial and final transcript semantics.
- Endpointing, cancellation, reset, and shutdown behavior.
- Model load errors, corrupt/missing-file errors, and memory/resource limits.
- Timing and result metadata without storing speech content.

Model code, model weights, training data, and language resources are separate licensing and provenance items. A model must not be bundled or offered for download until its chain of rights, exact source revision, integrity hash, use restrictions, notices, and redistribution conditions are documented. Deliver approved resources through the Brightdesk-controlled language-resource process. Do not download arbitrary models directly from third-party hosts at runtime.

## Product integration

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

Exact Cargo lockfile and native artifact checksums; streaming model and model-rights selection; resampling strategy; buffer/latency budgets; VAD/endpointing; product adapter API; hardware benchmarks; model-resource packaging; installer/legal notices; and separate Windows, macOS, and Linux acceptance evidence.
