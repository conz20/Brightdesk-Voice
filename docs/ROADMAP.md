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

## Phase 2 — Provider-neutral ASR contract
- [x] Define versioned borrowed PCM input, language selection, provider capability, transcript event, and timing contracts in brightdesk-voice-asr-api v1.
- [x] Define worker-thread-only provider operations for start, input finish, event polling, cancellation, and reset.
- [ ] Define provider warm-up, shutdown, and detailed lifecycle guarantees.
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

## Phase 5 — Ten-product integration
The owner has approved shared dictation integration into the existing ten products. Voice remains infrastructure, not product eleven.
- [ ] Define the shared product-facing dictation API and active-microphone indication.
- [ ] Add adapters for Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do, and Workspace.
- [ ] Keep transcript insertion under each product's control and never upload audio or dictated text.
- [ ] Verify permissions, accessibility, cancellation, and transcript insertion in each product.

## Release status
There is no customer-ready release or installer. Dictation is the approved capability, but audio capture, local recognition, platform verification, and ten product adapters remain incomplete.
