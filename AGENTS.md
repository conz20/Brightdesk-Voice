# Brightdesk Voice contributor instructions

## Repository purpose and scope

Brightdesk-Voice is shared, local voice and dictation engineering infrastructure. It is not a customer product or an eleventh member of the Brightdesk portfolio.

The customer portfolio contains exactly ten products: Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace. Brightdesk Office Suite is their shared desktop experience. Brightdesk-AI is private engineering tooling. Do not create additional products or add Outlook, OneDrive, Teams or other unapproved products.

## Current toolchains

Use these latest official stable baselines, checked on 2 December 2026:

- Node.js **26.14.0 LTS** for catalogue validation, scripts, tests and CI.
- Rust **1.100.1 stable** for the Cargo workspace, formatting, tests and Clippy.
- The workspace minimum supported Rust version in `Cargo.toml` remains **1.88**. Do not raise it unless compatibility has been reviewed and approved.

This repository does not use Electron or electron-builder. Do not add them just to match a portfolio-wide version list.

Keep `package.json`, `rust-toolchain.toml`, CI, formatting, tests and documentation aligned. Use stable releases only; exclude Alpha, Beta, Release Candidate, Nightly and other prereleases. Before a future version update, verify the official upstream release and update all applicable pins and regression checks together. Do not silently downgrade a toolchain to make checks pass.

## Audio privacy and user control

The intended feature is on-device speech-to-text dictation. Keep microphone capture, audio processing, recognition and transcript handling local to the device.

- Microphone capture must begin only after a clear user action and operating-system permission.
- Show a visible microphone-active or recording state while capture is active.
- Provide an obvious stop and cancel path and release the capture stream promptly.
- Do not implement background recording or automatic recording on app launch.
- Keep audio transient in bounded memory by default. Do not create persistent recordings unless a separately approved feature requires them and its retention controls are reviewed.
- Never upload recordings, transcripts, voice samples, embeddings or customer document content to Brightdesk-AI, Brightdesk-Services or third-party services.
- Do not add remote speech recognition, cloud inference, transcription APIs, telemetry, analytics, advertising, crash reporting or audio-content logging.
- Treat device names, file names, model metadata and native backend responses as untrusted input.

## Recognition models, language data and licensing

A language inventory or upstream model claim is not proof of verified recognition support. A no-op or scripted test recognizer is test support, not speech recognition.

CPAL, Sherpa-ONNX and individual model families are candidates until their dependency versions, source, security, licence, model-weight provenance, offline delivery and platform behavior have been reviewed. A runtime licence does not grant rights to model weights or training data. Do not add binaries, model weights or native archives to customer builds without explicit provenance and redistribution approval.

Do not fetch third-party language catalogues, speech corpora, model weights, executables or native libraries at ordinary application runtime. Any future resource discovery and distribution must remain Brightdesk-controlled and locally verifiable.

## Repository and product boundaries

- Voice remains shared supporting infrastructure, not a standalone customer product.
- Product applications own their dictation controls, microphone indication, permission messaging and transcript insertion UI.
- Brightdesk-Services is optional owner-operated experimental infrastructure and must not become a Voice or customer-product dependency.
- Keep all customer audio, transcripts and documents on the local device.
- Do not introduce paid services, subscriptions, customer accounts, sign-in, licence activation, cloud sync, hosted collaboration or remote processing.
- Preserve original Brightdesk branding and third-party notices. Adobe is a capability reference only; never install, bundle or depend on Adobe software or services.

## Development and verification

- Work on a dedicated feature branch and use pull requests.
- Read the README, architecture, threat model, dependency/licence policy and the relevant crate documentation before changing implementation.
- Keep Cargo dependencies locked and review native dependency provenance before adding them.
- Add regression tests for behavioral changes. Use synthetic audio and fake backends; never commit real microphone captures or customer transcripts.
- The existing backend-neutral capture tests do not prove a real microphone opens. A test recognizer does not prove speech inference works.
- Run the Node.js validators/tests and Rust format, workspace tests and Clippy checks on the exact approved toolchains.
- The repository foundation workflow uses GitHub-hosted Ubuntu, read-only permissions and a manual gate that defaults to disabled. It runs only after the owner confirms included Actions compute is available. Do not depend on a personal computer, private/self-hosted runner or paid overage. Linux tests do not prove macOS microphone or hardware acceptance.
- Keep CI read-only. Do not add automatic formatting workflows that commit or push changes back to a branch.
- Do not claim real microphone capture, model inference, language accuracy, cross-platform acceptance, customer integration or release readiness without exact platform evidence.
- Do not publish releases, alter packaging, change repository visibility, permissions, secrets, branch protection or Actions spending settings without owner approval.


## Mandatory Brightdesk portfolio isolation

This repository belongs only to the Brightdesk portfolio. The complete cross-repository allowlist is this exact set of 29 repositories owned by `conz20`:

- `conz20/Brightdesk-suite`
- `conz20/Brightdesk-Pages`
- `conz20/Brightdesk-Sheets`
- `conz20/Brightdesk-Decks`
- `conz20/Brightdesk-Notes`
- `conz20/Brightdesk-Database`
- `conz20/Brightdesk-Forms`
- `conz20/Brightdesk-AI`
- `conz20/Brightdesk-Lists`
- `conz20/Brightdesk-Planner`
- `conz20/Brightdesk-To-Do`
- `conz20/Brightdesk-Workspace`
- `conz20/Brightdesk-Fonts`
- `conz20/Brightdesk-Localization`
- `conz20/Brightdesk-Engine`
- `conz20/Brightdesk-Design-System`
- `conz20/Brightdesk-Common-Libs`
- `conz20/Brightdesk-Common-Actions`
- `conz20/Brightdesk-Developer-Tools`
- `conz20/Brightdesk-Extensions`
- `conz20/Brightdesk-Wiki`
- `conz20/Brightdesk-Release-Tools`
- `conz20/Brightdesk-Services`
- `conz20/Brightdesk-Type-Preview`
- `conz20/Brightdesk-Assets`
- `conz20/Brightdesk-Printing`
- `conz20/Brightdesk-Voice`
- `conz20/Brightdesk-Archives`
- `conz20/Brightdesk-Resource-Delivery`

Rules for every contributor, AI agent, workflow, scheduled job, event forwarder, audit, backup, restore, scan, report and Project #4 operation:

1. Treat the list above as a strict allowlist, not a naming convention. A `Brightdesk-` prefix, search result, installed-app entry or repository-owner match is not sufficient.
2. Validate the exact owner and full repository name against the allowlist before reading repository contents or processing issues, pull requests, branches, commits, workflow runs or metadata.
3. Never clone, fetch, inspect, back up, restore, scan, build, report on, dispatch events for, or track a repository outside this allowlist.
4. Project #4 may contain and reconcile work only from these 29 repositories. Never create a Project #4 card from an unapproved source or an unverified source marker.
5. Scope GitHub App tokens, checkouts, API calls and automation fan-out to the exact allowed repositories. Do not use owner-wide or prefix-based fallbacks.
6. If an inventory is incomplete or a source cannot be matched exactly, fail closed and make no board changes. Do not silently widen the scope.
7. Adding a repository to the allowlist requires a separate, explicit owner instruction and coordinated updates to the monitor, event receiver, token scopes, tests and repository instructions.

No unrelated repository or project is part of Brightdesk. Keep all Brightdesk work, automation, credentials, tracking, documentation and artifacts inside the allowlist above. Read this rule together with `.github/skills/brightdesk-portfolio-boundaries/SKILL.md` where that skill exists.
