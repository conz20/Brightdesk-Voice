# Brightdesk-Voice

**Status:** private engineering research and prototype repository  
**Release status:** not approved for customer use  
**Customer product:** none — this is shared engineering infrastructure, not an eleventh Brightdesk product.

Brightdesk-Voice is the shared local-first speech-to-text dictation engine for the ten approved Brightdesk products: Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do, and Workspace. It is engineering infrastructure, not an eleventh product. Product adapters and customer-facing dictation are not yet implemented.

## Non-negotiable boundaries

- Local processing by default; offline operation must remain possible.
- No cloud inference, third-party voice API, subscription, telemetry, analytics, or customer-audio upload.
- No automatic model or binary downloads from third-party hosts at runtime.
- No chat-platform integrations.
- Integration is scoped to the ten approved products only; no eleventh product is to be created. Customer release still requires separate approval.
- No pretrained weights, datasets, audio recordings, or binary artifacts in Git until provenance, licensing, size, security, and distribution have been approved.
- Do not copy code from unlicensed or unverified reference projects.
- Preserve Brightdesk's approved toolchain versions; do not downgrade them to satisfy a research dependency.
- Keep source, documentation, and development history in GitHub. A developer workstation must not be a required source or storage location.

## Foundation on main

The initial engineering foundation has been merged into `main`.

- [Architecture](ARCHITECTURE.md)
- [Threat model](docs/THREAT-MODEL.md)
- [Dependency and licence policy](docs/DEPENDENCY-AND-LICENCE-POLICY.md)
- [Model and dependency provenance register](docs/MODEL-AND-DEPENDENCY-PROVENANCE.md)
- [Audio device discovery and capture boundary](docs/AUDIO-DEVICE-DISCOVERY.md)
- [Roadmap](docs/ROADMAP.md)
- [Benchmarking method](docs/BENCHMARKING.md)
- [Architecture decision record](docs/DECISIONS/0001-provider-neutral-audio-pipeline.md)
- [Contribution guide](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Repository licence decision](docs/LICENCE-DECISION.md)

## Current implementation branch

A dependency-free Rust workspace, bounded sample-buffer prototype, and provider-neutral local recognition contract are being developed on feature branches and reviewed through draft pull requests.

The buffer preallocates its storage, has a fixed capacity, uses non-blocking lock attempts, rejects overflowing writes atomically, and counts samples dropped because of overflow, contention, or a poisoned lock. Push/pop use up to two contiguous copies across ring wraparound. The 18 written unit tests cover FIFO order, wraparound, capacity limits including the exact configured maximum, exact-capacity writes, oversized-block rejection, atomic and wrapped overflow, empty writes and reads, partial reads, contention (including statistics access), poisoned locks, and deterministic reference-queue comparisons; they have not yet passed a Rust test run.

This is a pipeline primitive only. It does not enumerate audio devices, open a microphone, play audio, or use CPAL. CPAL 0.18.2 remains a candidate only. The [static manifest audit](docs/CPAL-0.18.2-CANDIDATE-AUDIT.md) records its target dependencies and native build requirements; the full dependency, licence, security, platform, and offline-build review remains open.

## Provider-neutral recognition contract

The `brightdesk-voice-core` crate now includes a feature-gated `testing::NoopRecognizer` for pipeline tests. It counts accepted audio frames only, stores no samples and emits no text. Seven integration tests cover its session and cancellation lifecycle. CI enables the `test-support` feature while normal builds leave it disabled by default.

The `brightdesk-voice-core` crate defines the shared boundary for model identity/capabilities, BCP 47 language selection, confidence-aware detection, supported PCM formats, streaming/utterance/batch modes, partial/final transcript segments, cancellation, and typed errors. Audio chunks are borrowed and capped at 4 MiB based on the actual PCM sample representation. Explicit user language selection always takes precedence over automatic detection. An uncertain or unsupported detection requires user correction rather than silently choosing another language. The contract rejects remote-only models and preserves transcript Unicode text unchanged.

This is interface code only. It does not open a microphone, capture audio, load model weights, or perform speech recognition. The crate has no third-party dependencies. See [Recognition contract](docs/RECOGNITION-CONTRACT.md).

## Verification status

The new Rust tests and lint checks are defined in GitHub Actions, but have not been executed successfully. The private self-hosted macOS ARM64 runner must be assigned before they can run. The runner issue is tracked in [issue #3](https://github.com/conz20/Brightdesk-Voice/issues/3). Do not treat the code as tested or cross-platform verified until the checks actually execute and pass.

## Next engineering sequence

1. Verify the bounded buffer code with the pinned Brightdesk Rust toolchain.
2. Implement the owner-approved CPAL 0.18.2 backend after the exact dependency lockfile, offline build, licence and security checks.
3. Complete input/output device enumeration, test-signal playback, and transient microphone capture with explicit lifecycle handling.
4. Measure behavior separately on Windows, macOS, and Linux.
5. Integrate the same shared engine into the ten already-approved Brightdesk products through product-owned adapters and insertion targets.

No model weights have been approved for redistribution. Customer-facing dictation, installers, and release remain incomplete.
