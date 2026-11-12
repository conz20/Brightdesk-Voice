# Architecture

**Status:** approved direction for the shared local dictation engine; initial dependency-free audio and ASR contract primitives remain under review. No platform audio or ASR runtime is approved.

## Goal

Build a local-first speech-to-text dictation engine shared by the ten approved Brightdesk products. Voice is infrastructure, not an eleventh product. The engine captures microphone audio, recognises speech locally, and returns text to a requesting product. Voice conversion, voice cloning, and remote speech processing are outside this scope.

## Proposed pipeline

1. **Control plane:** owns device selection, lifecycle, cancellation, configuration, and typed errors.
2. **Device adapters:** isolate operating-system APIs and report capabilities.
3. **Capture boundary:** receives frames and places them into preallocated, bounded buffers.
4. **Recognition boundary:** passes audio chunks through the provider-neutral ASR contract. Audio capture must remain testable with recognition disabled.
5. **Playback boundary:** drains bounded output buffers to the selected device.
6. **Measurement boundary:** records timing and resource measurements, never audio content.

The dependency-free Rust workspace contains a bounded in-memory sample buffer and a provider-neutral ASR contract crate. The buffer is a lower-level pipeline primitive, not an audio device implementation. The ASR crate defines validated PCM chunks, recognizer capabilities, session configuration, partial/final transcript events, typed errors, and a worker-thread provider interface. It has no model, network, capture, or persistence dependency. The buffer allocates fixed storage once, uses try-lock access rather than waiting on the other endpoint, rejects a complete write when it does not fit, and reports samples dropped due to overflow, contention, or a poisoned mutex. Its maximum sample payload is bounded.

## Real-time callback rules

Audio callbacks must be short and predictable. They must not perform file or network I/O, allocate memory, wait on blocking locks, invoke model inference, or write audio content to logs. Communication with worker threads must use bounded buffers with explicit overflow and underflow behavior. Queues must never grow without limit.

The current buffer uses a mutex with non-blocking try-lock operations; it is not lock-free. A contended or poisoned operation returns immediately and reports a dropped or unavailable block. Do not hold its lock outside the short buffer operation. Callback suitability still needs measurement under representative load.

## Lifecycle contract

The implementation must support device enumeration and selection, capture/playback start and stop, idempotent cancellation and shutdown, device removal and reconnection, default-device changes, and clear errors when a device becomes unavailable. A failed device must not leave a background stream running indefinitely.

## Provider-neutral speech-recognition boundary

A speech-recognition provider must not own device capture, playback, or product UI. The new `brightdesk-voice-asr-api` crate defines version 1 of the recognizer contract. It accepts bounded borrowed PCM chunks with sample rate, channel count, monotonic timestamp, and sequence number; advertises supported modes and formats; and emits separate partial and final Unicode transcript events. It exposes explicit start, finish, cancel, poll, and reset operations. Every provider implementation runs on a dedicated worker thread, never on the audio callback. The API validates configuration against provider capabilities before model work begins. No model or framework is selected by this contract.

## Privacy boundaries

- Audio is transient and in memory by default; no recording or persistence by default.
- No network path is part of the audio pipeline.
- Audio must never be sent to Brightdesk-AI or another remote service.
- Logs may contain necessary device/timing/error metadata only; never audio frames, transcripts, embeddings, or voice samples.
- Any future recording feature requires separate use-case, consent, retention, and owner approval.

## Platforms

Windows, macOS, and Linux are evaluation targets. Support is not claimed until capture, playback, device changes, packaging, and tests are verified on each platform. Missing evidence must be labelled unverified.

## Open decisions

Audio backend and versions; supported formats and resampling; buffer/latency budgets; provider contract details; accelerator policy; build, packaging, signing, and distribution.
