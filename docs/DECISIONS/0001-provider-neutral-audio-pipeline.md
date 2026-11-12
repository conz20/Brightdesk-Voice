# ADR 0001: Keep device I/O independent of conversion providers

- **Status:** Accepted for the initial proof-of-concept architecture
- **Date:** 2026-11-12
- **Scope:** Repository architecture only

## Context
Audio capture and playback must be testable without downloading, installing, or running a voice model. Model frameworks and accelerator requirements can change independently of operating-system audio support.

A provider-specific design would couple device lifecycle, buffer management, model loading, and model failure. It would also make local-only behavior harder to verify and audio latency harder to measure separately.

## Decision
Keep device enumeration, capture, playback, cancellation, and device-loss recovery in a provider-independent audio layer. Define a narrow, versioned conversion boundary above it. The first audio I/O proof of concept must operate with conversion disabled.

No model framework or conversion provider is selected by this decision.

## Consequences

**Benefits**
- Device behavior can be tested without model assets.
- Provider changes do not require rewriting device adapters.
- Offline audio I/O remains available when no provider is installed.
- Capture/playback latency can be measured separately from conversion latency.

**Costs and open questions**
- The interface must define timing, formats, buffering, and error behavior.
- Moving frames across the boundary may add latency and memory pressure.
- A provider must prove bounded execution and cancellation behavior.

## Revisit when
A measured prototype shows unacceptable overhead or a concrete platform API requires a change. Any change must include benchmark evidence and a new decision record.
