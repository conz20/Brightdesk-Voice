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
- Keep model inference on a dedicated worker thread; never call it from a real-time audio callback.
- Preserve Unicode transcript text and language/locale metadata; do not silently translate or transliterate.
- Do not downgrade approved Brightdesk toolchain versions.

## Pull requests
Every pull request should describe the change and its purpose, tests and platforms actually run, any platform that remains unverified, dependency/licence/security/provenance changes, relevant latency/resource measurements, privacy impact, and remaining limitations.

Compilation alone does not prove platform support. Capture, playback, device changes, cancellation, and packaging evidence are required.

## Releases
The owner has approved the shared dictation engine's integration scope across the ten existing Brightdesk products. Do not create an eleventh product. Do not create public releases, publish packages, or distribute model assets until their separate release and rights gates pass.
