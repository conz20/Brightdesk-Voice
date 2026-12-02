# Brightdesk Security Policy

**Repository:** Brightdesk-Voice  
**Purpose:** Supporting local voice-input and audio functionality  
**Owner model:** Owner-controlled; repository access requires explicit approval for this repository and task.

## Supported versions

The Brightdesk 0.1.0 release is in preparation. Security fixes are assessed against the default `main` branch and the exact affected commit. Platform-specific audio capture must record its supported operating-system and permission assumptions.

## Reporting a vulnerability

Do not publish vulnerability details, exploit steps, credentials, private data or unreleased security information in public issues, pull requests, discussions or commits.

- **Public repositories:** Use GitHub's **Security → Report a vulnerability** option only when it is visible and enabled. A `SECURITY.md` file alone does not enable private vulnerability reporting.
- **If private reporting is unavailable:** Request a private reporting route without technical details, exploit code, secrets or sensitive material.
- **Private repositories:** Use an owner-approved private channel. Do not copy private source, recordings, transcripts, audio samples or diagnostic data to an unapproved external service.

No bug bounty or fixed response-time commitment is offered. Use synthetic audio and never attach personal information, credentials, tokens, signing keys or recovery codes.

## Scope and audio privacy

This policy covers microphone access, operating-system permissions, audio capture, local recording, encoding, playback, storage, native dependencies and packaging.

- Start microphone capture only after an explicit user action and clear permission.
- Make recording status visible and provide a clear stop/cancel path.
- Keep recordings and speech data on the device; do not upload or remotely process customer audio.
- Keep audio transient in bounded memory by default; do not record in the background or persist recordings automatically.
- Operational diagnostics must never contain recorded audio or dictated text.
- Verify model and language-resource provenance, file integrity and size before use.
- Pin and verify build-time dependencies and native archives. Ordinary application runtime must not fetch arbitrary libraries, models or executables from third-party hosts.
- Do not introduce transcription uploads, telemetry, advertising, analytics or remote AI processing.
- Apply recording limits and clean up temporary data without deleting user-owned recordings unexpectedly.
- Treat audio files and metadata as sensitive user content.

## Response and handling

- Treat reports as confidential and share details only with people explicitly approved by the project owner.
- Preserve only the minimum non-sensitive evidence needed to investigate.
- Revoke or rotate exposed credentials; removing them from a later commit is not sufficient.
- Record the affected platform, permission boundary, capture path, fix commit and verification.
- Coordinate public disclosure only after the issue and fix have been assessed.

## Repository access

A report, issue, pull request, fork or contribution does not grant repository access. CODEOWNERS requests review but does not enforce it unless a matching branch rule requires code-owner approval.

## Release security

Do not claim microphone permission, recording isolation, local retention or platform compatibility is verified until the actual app has been tested on the corresponding operating system with synthetic audio and explicit permission.
