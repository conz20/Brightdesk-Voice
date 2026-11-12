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
