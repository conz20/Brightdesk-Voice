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
- [ ] Review and verify the bounded in-memory sample-buffer prototype (currently on a feature branch; not merged or test-passed).
- [ ] Complete CPAL 0.18.2 dependency, licence, notice, security, and compatibility review before adoption (see [static manifest audit](CPAL-0.18.2-CANDIDATE-AUDIT.md); full review remains open).
- [ ] Add an approved audio backend with an exact locked dependency set.
- [ ] Enumerate input and output devices.
- [ ] Capture and play a bounded generated test signal without persisting microphone content.
- [ ] Support cancellation and idempotent shutdown.
- [ ] Handle permission denial, unsupported formats, busy devices, device removal, and reconnection.
- [ ] Measure buffer contention, overflows, callback latency, and dropouts.
- [ ] Record separate Windows, macOS, and Linux evidence; label missing evidence unverified.

## Phase 2 — Provider-neutral processing contract
- [ ] Define versioned input/output frame and timing contracts.
- [ ] Define initialization, warm-up, cancellation, error, and shutdown.
- [ ] Add a no-op provider so audio remains testable without a model.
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

## Phase 5 — Separate integration decision
No customer-product integration is included in the current approval. Any proposal must identify the use case, product owner, UI/consent behavior, compatibility plan, support model, security review, release evidence, and rollback plan, then receive separate owner approval.

## Release status
There is no customer-ready release, installer, or promise of voice conversion in any Brightdesk product.
