# Security policy

## Scope
This policy covers Brightdesk-Voice source, build configuration, dependencies, the audio pipeline, the model-provider boundary, and future artifacts.

## Reporting
Because this repository is private, report suspected vulnerabilities through a private channel approved by the repository owner. Do not disclose details in a public issue, pull request, or discussion.

Do not include customer recordings, microphone captures, transcripts, embeddings, credentials, access tokens, or other sensitive material in a report. Describe the affected component and use a minimal synthetic reproduction where possible.

## Response principles
- Stop affected capture, processing, or distribution when safety is uncertain.
- Preserve only non-sensitive facts needed to reproduce and fix the problem.
- Assess whether audio could have been persisted, logged, or transmitted outside the approved local boundary.
- Review dependency and model provenance when the supply chain may be involved.
- Record the fix and verification without retaining sensitive source audio.

## Security-sensitive changes
Audio persistence, network access, model artifacts, voice identity, consent, signing, and distribution require explicit review before merge.


## Voice privacy and operating requirements


The intended product behavior is:

- Recognition runs on the device; no cloud inference or third-party speech API is part of the dictation path.
- Microphone capture is started by the user, visibly indicated and stoppable.
- Audio is transient and held in bounded memory by default. No background recording or automatic audio persistence.
- Audio, transcripts, voice samples, embeddings and customer document content are never uploaded to Brightdesk-AI or another remote service.
- No telemetry, analytics, advertising, crash reporting, customer accounts, subscriptions or paid runtime services.
- Operational diagnostics must not contain recorded audio or dictated text.
- Model and language resources are separately provenance-, licence-, integrity- and size-checked.
- Build-time dependencies and native archives must be pinned and verified. Ordinary application runtime must not fetch arbitrary libraries, models or executables from third-party hosts.

These are product and engineering requirements; they are not a claim that the complete runtime has already passed privacy or platform acceptance testing.
