# Brightdesk-Voice ASR API contract

**Status:** version 1 contract under review. No ASR provider is integrated or approved by this document.

## Purpose

Provide one narrow interface between the local audio worker and replaceable speech-recognition providers. Device capture, audio buffering, model inference, product UI, and transcript insertion remain separate responsibilities.

The Rust crate is `brightdesk-voice-asr-api`. It has no third-party dependencies and forbids unsafe Rust.

## Audio input

- Input is borrowed interleaved `f32` PCM.
- Supported contract range: 8,000–192,000 samples/second and one to eight channels.
- A chunk must contain complete interleaved frames, finite samples, and no more than 4 MiB of sample data.
- Each chunk carries a caller-provided sequence number and a monotonic capture timestamp.
- The chunk wrapper borrows samples; it does not copy or retain them.
- The caller owns sample storage for at least the duration of the provider call.
- Resampling, channel downmixing, and device format conversion belong in the worker pipeline, not the device callback.

Chunk construction checks each sample and is therefore worker-thread work. The device callback must not construct chunks or invoke a recognizer. Its only permitted work is bounded, predictable capture-buffer handling and signalling the worker.

## Language selection

A session selects either automatic language identification or one explicit language tag. Explicit tags use conservative BCP 47 subtag syntax, preserve the caller's casing, and must also exist in the reviewed Brightdesk language registry. Syntax validation is not a substitute for registry validation or evidence that a model recognises the language.

A provider must reject unsupported language/mode/format combinations before running inference. It must never silently translate or transliterate dictated text.

## Capability validation

The provider advertises:
- Streaming and/or utterance recognition modes.
- Supported sample rates and channel counts.
- The exact BCP 47 language tags the provider can recognise.
- Automatic language identification support.
- Partial transcript support.
- Punctuation support.

The shared API validates the requested mode, format, exact language support, and optional features before a session starts. Provider language tags must be explicitly declared, valid, and unique without regard to case. A model cannot accept a language merely because it exists in Brightdesk's larger global catalogue. Automatic language identification is rejected when the provider has no declared language coverage. `RecognizerCapabilities::validate_event` also rejects partial/final results that claim a language outside the provider's declared set; an absent result tag is allowed when identification is unreliable. Partial results are only valid for streaming mode.

## Session lifecycle

1. `start` begins a new session using a validated configuration and audio format.
2. `push_audio` supplies bounded chunks from the recognition worker.
3. `poll_event` returns immediately with the next available output, or `None`.
4. `finish` closes input; final events may still need polling.
5. `cancel` discards unfinished work.
6. `reset` returns the provider to its idle state.

Providers must define and test session-state behavior, error handling, resource exhaustion, and cancellation. No audio callback may wait for ASR inference.

## Output events

- `Partial` replaces the current provisional transcript revision.
- `Final` contains stable Unicode text, a segment sequence, session-relative start/end offsets, and an optional BCP 47 language tag.
- `Completed` indicates that no more output events remain for that session.

A provider must validate each event with its own `RecognizerCapabilities::validate_event` before exposing it to a product. Report `None` for a language tag when the provider cannot identify the result reliably; never attach an unsupported tag.

Text is returned exactly as produced. The API does not normalise Unicode or apply English-only punctuation rules. No confidence score is exposed until providers can define a consistent, documented interpretation.

## Privacy and resource rules

- Providers are local-only.
- They must not access the network or download model files.
- Model assets must already be present and integrity-checked before session start.
- Audio and transcript data must not be written to logs or telemetry.
- The API does not persist audio or transcripts.
- Transcript insertion remains the responsibility of the requesting Brightdesk product.
- Model and dataset rights are assessed independently from the recognizer library licence.

## Not included

This contract does not implement microphone capture, CPAL, resampling, VAD, endpointing, model loading, ASR inference, language packs, a no-op provider, or a customer-product adapter. It does not establish platform support or recognition quality.

## Verification

The current contract branch contains 31 integration tests and two crate unit tests. These are written but have not yet been compiled or run. The contract has focused tests for format and chunk bounds, malformed/non-finite samples, BCP 47 syntax, provider capability checks, Unicode transcript preservation, timing boundaries, and worker-thread ownership. Rust compilation, tests, and Clippy remain pending a successful run on the approved private macOS ARM64 runner.
