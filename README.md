# Brightdesk-Voice

**Status:** private engineering research and prototype repository  
**Release status:** not approved for customer use  
**Customer product:** none — this is shared engineering infrastructure, not an eleventh Brightdesk product.

Brightdesk-Voice investigates local audio capture, playback, and a provider-neutral voice-processing pipeline for possible future Brightdesk use. The first milestone is a safe, measurable cross-platform audio proof of concept. No customer product is integrated at this stage.

## Non-negotiable boundaries

- Local processing by default; offline operation must remain possible.
- No cloud inference, third-party voice API, subscription, telemetry, analytics, or customer-audio upload.
- No automatic model or binary downloads from third-party hosts at runtime.
- No chat-platform integrations.
- No customer product integration or release without separate approval.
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
- [Roadmap](docs/ROADMAP.md)
- [Benchmarking method](docs/BENCHMARKING.md)
- [Architecture decision record](docs/DECISIONS/0001-provider-neutral-audio-pipeline.md)
- [Contribution guide](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Repository licence decision](docs/LICENCE-DECISION.md)

## Current implementation branch

A dependency-free Rust workspace and bounded sample-buffer prototype are being prepared on the [bounded-audio-buffer branch](https://github.com/conz20/Brightdesk-Voice/tree/feature/bounded-audio-buffer).

The buffer preallocates its storage, has a fixed capacity, uses non-blocking lock attempts, rejects overflowing writes atomically, and counts samples dropped because of overflow, contention, or a poisoned lock. Push/pop use up to two contiguous copies across ring wraparound. The 18 written unit tests cover FIFO order, wraparound, capacity limits including the exact configured maximum, exact-capacity writes, oversized-block rejection, atomic and wrapped overflow, empty writes and reads, partial reads, contention (including statistics access), poisoned locks, and deterministic reference-queue comparisons; they have not yet passed a Rust test run.

This is a pipeline primitive only. It does not enumerate audio devices, open a microphone, play audio, or use CPAL. CPAL 0.18.2 remains a candidate only. The [static manifest audit](docs/CPAL-0.18.2-CANDIDATE-AUDIT.md) records its target dependencies and native build requirements; the full dependency, licence, security, platform, and offline-build review remains open.

## Verification status

The new Rust tests and lint checks are defined in GitHub Actions, but have not been executed successfully. GitHub's current runner-startup issue is tracked in [issue #3](https://github.com/conz20/Brightdesk-Voice/issues/3). Do not treat the code as tested or cross-platform verified until the checks actually execute and pass.

## Next engineering sequence

1. Verify the bounded buffer code with the pinned Brightdesk Rust toolchain.
2. Complete CPAL 0.18.2's dependency and licence review before adoption.
3. Add input/output device enumeration, test-signal playback, and transient capture with explicit lifecycle handling.
4. Measure behavior separately on Windows, macOS, and Linux.
5. Consider customer integration only through a separate, explicitly approved decision.

No model weights, customer-product integration, installer, or customer release has been approved.
