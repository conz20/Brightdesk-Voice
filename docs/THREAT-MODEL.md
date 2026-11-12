# Threat model

**Status:** initial engineering baseline, not a security certification.

## Assets
Live microphone input and output; device lifecycle; provider configuration and model artifacts; build inputs and releases; user consent; diagnostic information that could reveal device or activity.

## Trust boundaries
1. Operating-system audio devices and drivers.
2. Third-party dependencies and model artifacts, untrusted until reviewed and pinned.
3. Future providers behind a narrow interface.
4. Local user configuration, which must be validated.
5. GitHub CI and release artifacts as part of the software supply chain.

There is no remote audio-processing service in the approved design.

## Threats and controls

| Threat | Required control | Evidence still needed |
|---|---|---|
| Capture without clear user intent | Explicit capture start, active-state indication in any future UI, local-only data path, no default recording | Product consent design and data-flow tests |
| Audio or derived data leaks through logs | Never log audio frames, transcripts, embeddings, or voice samples | Automated log/diagnostic review |
| Buffer overrun or unbounded memory | Bounded preallocated buffers and explicit overflow policy | Unit and stress tests |
| Device removal leaves capture active | Device-loss state and cancellation/recovery path | Platform integration tests |
| Malformed provider output affects playback | Validate frame counts, format, timestamps, and bounds | Negative and fuzz tests |
| Compromised model artifact | Verify provenance, hash, licence, origin, and integrity | Artifact intake and signature strategy |
| Dependency compromise or licence conflict | Exact versions, lockfiles, source review, notices, vulnerability review | Dependency gate |
| Deceptive voice impersonation | Consent-based scope, documented rights, misuse review; no third-party/public-figure voice model without explicit approval | Separate abuse and release review |
| Sensitive data committed to Git | No recordings or credentials in commits; review and scanning where available | CI and repository settings review |

## Misuse boundary
This repository does not approve generating or imitating any real person's voice. Future providers and models need documented rights for source code, weights, training data, intended use, and distribution. Consent and anti-impersonation controls require review before proposing a user-facing capability.

## Incident handling
Stop the affected stream or provider when a privacy or integrity boundary is uncertain. Preserve non-sensitive diagnostic facts only. Do not attach customer audio, transcripts, credentials, or private recordings to issues or pull requests.

## Review triggers
Revisit this document if persistence, network access, a provider, model weights, new telemetry, a new platform, or product integration is proposed.
