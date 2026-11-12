# ADR 0004: Establish a provider-neutral local recognition contract

- **Status:** Accepted as the shared API direction; implementation verification remains open
- **Date:** 2026-11-13
- **Scope:** Brightdesk-Voice shared engine and its ten approved product adapters

## Context

The ten Brightdesk products need one shared local dictation engine. The engine must be able to change recognition models without coupling product UI, microphone lifecycle, PCM format handling, language selection, or transcript insertion to a vendor SDK.

A remote inference path would breach Brightdesk's local-only privacy boundary. A fixed English-first interface would also make broad multilingual coverage, dialect/locale metadata, code-switching, and native-script preservation difficult to add safely.

## Decision

Define a provider-neutral Rust contract in `brightdesk-voice-core` with:

- Immutable model identity and explicit capability metadata.
- BCP 47 language identifiers, preserving distinct language subtags and macrolanguages.
- Explicit user-selected language priority and confidence-aware automatic detection.
- Declared inference modes and supported sample rates, channels, and PCM representations.
- Borrowed, validated audio chunks.
- Partial/final transcript segments with optional language and timing metadata.
- Typed, content-free errors and session finish/cancel semantics.
- An offline-only capability requirement that rejects remote-only models.

Keep microphone/device I/O and product UI outside the recognition contract. No specific model framework or weights are selected by this decision. The interface crate has no third-party runtime dependency.

## Consequences

**Benefits**
- Products can share one engine contract without binding to a model vendor.
- Device and buffer code can be tested without model weights.
- User language choice cannot be silently replaced by model detection.
- Model capability and format mismatches can be rejected before audio is handed to a provider.
- Unicode transcript text is retained without forced translation or transliteration.
- Remote inference is excluded by construction at the capability boundary.

**Costs and open work**
- The contract must be compiled and tested with the pinned Brightdesk Rust toolchain.
- Provider adapters are internal implementations behind a crate-private backend trait; product crates only consume the public safe recognizer interface. The validated wrapper enforces the requested audio format on each chunk. Cancellation must be idempotent and non-panicking because the wrapper invokes it on drop and after failed finalisation.
- A feature-gated no-op provider and seven integration tests have been added for pipeline testing without model weights; 31 core unit tests now cover the language/audio/session contract, including automatic cancellation after active-session drop and failed finalisation. Their Rust execution remains pending. Real local model adapters, VAD/endpointing, model resource loading, and native platform verification remain future work.
- A model's claimed language list does not prove recognition quality.

## Revisit when

A measured model/runtime integration requires a change to the PCM or session contract. Any change must include regression tests and documented resource, latency, language-quality, security, and licence evidence.
