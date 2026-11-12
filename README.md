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

## Initial engineering sequence

1. Validate cross-platform audio device enumeration, capture, playback, cancellation, and device-loss recovery.
2. Define and test a versioned provider-neutral conversion interface.
3. Add reproducible latency, resource-use, dropout, and quality benchmarks.
4. Complete dependency, model, licence, security, privacy, and offline-delivery review.
5. Consider customer integration only through a separate, explicitly approved decision.

## Verification status

The foundation files are present on `main`. The first GitHub Actions run failed before any workflow step executed; no runner or job logs were recorded. CI is therefore **unverified**, not passing. No cross-platform audio behavior is claimed or implemented yet.

No runtime dependency, model weights, customer-product integration, installer, or customer release has been approved.
