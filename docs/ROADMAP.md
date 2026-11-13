# Roadmap

This roadmap is evidence-gated. Completing a document does not automatically approve the next phase.

## Phase 0 — Repository foundation
- [x] Private repository exists.
- [x] Scope and customer-product boundary recorded.
- [x] Initial architecture, threat model, and provenance rules drafted.
- [x] Foundation pull request reviewed and merged by the owner.
- [x] Confirm the live Brightdesk Rust toolchain: 1.99.1 toolchain, 1.88 workspace MSRV.
- [ ] Verify Actions runner startup and get a complete passing CI run.

## Phase 1 — Audio I/O proof of concept
- [ ] Review and verify the bounded in-memory sample-buffer prototype, including signed 16-bit PCM conversion directly into preallocated storage (22 tests written on draft PR #11; not merged or test-passed).
- [ ] Complete CPAL 0.18.2 dependency, licence, notice, security, and compatibility review before adoption (see [static manifest audit](CPAL-0.18.2-CANDIDATE-AUDIT.md); full review remains open).
- [ ] Add CPAL 0.18.2 with an exact locked dependency set after offline-build and licence/security checks. Owner has approved CPAL as the engineering direction; the full dependency admission remains open.
- [ ] Implement and verify the provider-neutral device catalogue, fail-closed capability probes, and explicit/default input/output selection (23 tests are written on draft PR #11; exact-head CI is pending).
- [ ] Implement actual Windows, macOS, and Linux enumeration through the pinned CPAL backend.
- [ ] Capture and play a bounded generated test signal without persisting microphone content.
- [ ] Support cancellation and idempotent shutdown.
- [ ] Handle permission denial, unsupported formats, busy devices, device removal, and reconnection.
- [ ] Measure buffer contention, overflows, callback latency, and dropouts.
- [ ] Record separate Windows, macOS, and Linux evidence; label missing evidence unverified.

## Phase 2 — Provider-neutral local recognition contract
- [ ] Verify the `brightdesk-voice-core` contract crate with the pinned Brightdesk Rust toolchain.
- [ ] Define and verify a provider-neutral local recognizer/session trait, capability metadata, typed errors, and partial/final transcript segments.
- [ ] Define and verify BCP 47 syntax handling that preserves specific language subtags and does not collapse macrolanguages.
- [ ] Define and verify explicit language selection, confidence-aware automatic detection, and an unsupported/uncertain fallback.
- [ ] Define and verify PCM format, channel/frame alignment, finite-sample, and model capability preflight checks.
- [ ] Run and verify the feature-gated no-op local recognizer/session tests without model weights (implementation and seven integration tests are now present; Rust execution is pending).
- [ ] Test malformed, late, missing, and oversized provider output.
- [ ] Keep device adapters independent of model frameworks.

## Phase 3 — Benchmark and candidate evaluation
- [ ] Build a reproducible benchmark harness.
- [ ] Measure end-to-end latency, real-time factor, CPU/RAM/GPU use, and dropouts.
- [ ] Define quality evaluation and human-review conditions.
- [ ] Publish hardware, OS, driver, format, buffer, and run conditions.
- [ ] Review code, model, weights, and dataset rights independently.
- [ ] Demonstrate offline installation and execution without third-party downloads.

## Phase 4 — Security and misuse review
- [ ] Complete privacy and threat-model review.
- [ ] Approve consent and active-capture indication requirements.
- [ ] Complete voice-rights and anti-impersonation review.
- [ ] Review dependency tree, notices, vulnerabilities, and artifact integrity.
- [ ] Set measurable acceptance thresholds before making performance claims.

## Phase 5 — Integration with the Brightdesk ecosystem
The owner has authorised one shared dictation engine for the ten existing products. Voice is not a separate customer product.

- [ ] Define the product-facing adapter API and insertion contract.
- [ ] Add a Pages adapter.
- [ ] Add a Sheets adapter.
- [ ] Add a Decks adapter.
- [ ] Add a Notes adapter.
- [ ] Add a Database adapter.
- [ ] Add a Forms adapter.
- [ ] Add a Lists adapter.
- [ ] Add a Planner adapter.
- [ ] Add a To Do adapter.
- [ ] Add a Workspace adapter.
- [ ] Keep microphone controls, active-capture indication, consent, and transcript insertion owned by each product UI.

## Release status
There is no customer-ready release, installer, or promise of voice conversion in any Brightdesk product.
