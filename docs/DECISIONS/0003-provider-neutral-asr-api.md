# ADR 0003: Introduce a provider-neutral local ASR contract

- **Status:** Proposed
- **Date:** 2026-11-13
- **Scope:** Brightdesk-Voice Rust API boundary

## Context

The ten Brightdesk products need one shared dictation engine, while language support will require multiple replaceable recognition models. Audio capture must remain independent from model execution. A model adapter must not open devices, own product UI, upload customer audio, or silently change the selected language.

The audio buffer is an audio-storage primitive, not a recognizer interface. A stable contract is needed before adding a model-specific runtime dependency.

## Decision

Introduce the dependency-free `brightdesk-voice-asr-api` crate, version 1, with:

- Bounded borrowed interleaved PCM chunks carrying explicit sample rate, channels, sequence, and monotonic timestamp.
- Automatic or explicit BCP 47 language selection.
- Provider capabilities, including an exact set of supported BCP 47 tags, and preflight configuration validation.
- Separate streaming partial and final Unicode transcript events, with result-language validation against the provider's declared language list.
- Explicit session start, input finish, non-blocking event polling, cancellation, and reset operations.
- Typed errors that do not contain audio or transcript content.

All recognizer operations run on a worker thread, never on a device callback. The provider interface does not load or download model assets; approved assets must already be available and integrity-checked.

## Options considered

### Provider-specific API

Would couple audio lifecycle and product code to one model framework and make changing models harder. Rejected.

### Call ASR directly from the audio callback

Would put unpredictable inference and model work on a real-time thread and risk dropouts. Rejected.

### Keep only the audio buffer and defer all recognizer contracts

Would postpone important decisions about format, timing, language selection, partial results, cancellation, and errors. Rejected.

## Consequences

**Benefits**
- Audio capture remains testable without an ASR model.
- Multiple local ASR providers can implement the same API.
- Language, format, and mode mismatches can be rejected before inference. A provider cannot claim support for a language that is not in its explicit capability list.
- Unicode text and partial/final transcript semantics are explicit.
- No runtime dependency or third-party download is introduced by the contract crate.

**Costs and limitations**
- The current interface does not implement recognition or prove that a selected model meets the advertised capabilities.
- Resampling, downmixing, endpointing, VAD, confidence semantics, and model loading remain future work.
- Providers must prove session-state and cancellation behavior.
- BCP 47 syntax checks do not prove that a language exists in the registry or that a model supports it.

## Revisit when

A concrete provider prototype demonstrates that the contract cannot express a required local model mode, language behavior, or lifecycle operation. Any change must include tests and measured evidence.
