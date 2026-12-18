# Contributing

This is a private engineering repository. Contributions must preserve the scope and privacy boundaries in README.md, ARCHITECTURE.md, and docs/THREAT-MODEL.md.

## Before changing code
1. Read the architecture and relevant decision records.
2. Check the current Brightdesk toolchain contract in the owning repositories.
3. Record every proposed dependency or model in the provenance register before use.
4. Do not add customer audio, personal recordings, voice samples, transcripts, embeddings, credentials, or generated model weights.
5. Keep changes focused and explain their measurable purpose.

## Engineering expectations
- Write a failing test before implementing new behavior or fixing a bug.
- Prefer bounded memory and explicit lifecycle state.
- Keep audio callbacks free of blocking work, allocation, file I/O, and network I/O.
- Handle device loss, cancellation, and malformed input explicitly.
- Keep device I/O independent of model-provider code.
- Do not introduce remote processing, telemetry, analytics, or automatic third-party downloads.
- Do not downgrade approved Brightdesk toolchain versions.

## Pull requests
Every pull request should describe the change and its purpose, tests and platforms actually run, any platform that remains unverified, dependency/licence/security/provenance changes, relevant latency/resource measurements, privacy impact, and remaining limitations.

Compilation alone does not prove platform support. Capture, playback, device changes, cancellation, and packaging evidence are required.

## Releases
Do not create public releases, publish packages, distribute model assets, or integrate this repository into a customer product without separate explicit approval.


## Licensing and contributions

Original Brightdesk-authored contributions accepted into this repository are
intended to be distributed under the repository's MIT License, subject to
[LICENSE-SCOPE.md](LICENSE-SCOPE.md). Contributors retain ownership of their
contributions; this repository does not request a copyright assignment.

Do not contribute code, data, model files, documentation, or assets copied
from another project unless the exact source and licence are recorded and the
licence permits the intended use and redistribution. Include all required
copyright, attribution, and licence notices. If the applicable rights are
unclear, leave the material out until written permission is obtained.

The repository MIT License does not replace, override, or extend a third-party
licence.
