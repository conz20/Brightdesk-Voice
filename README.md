# Brightdesk-Voice

**Role:** shared local voice and dictation infrastructure for Brightdesk  
**Status:** active engineering; implementation and verification in progress  
**Release:** not approved for customer use  
**Updated:** 10 December 2026

Brightdesk-Voice is the shared speech foundation for the ten approved Brightdesk products. Its intended customer capability is **on-device speech-to-text dictation**: a person starts microphone capture, speech is recognised locally, and the resulting text is returned to the product they are using.

Voice is engineering infrastructure, not an eleventh Brightdesk product.

## Brightdesk products

The shared engine is intended to integrate with exactly these ten products:

1. Pages
2. Sheets
3. Decks
4. Notes
5. Database
6. Forms
7. Lists
8. Planner
9. To Do
10. Workspace

Each product will provide its own dictation controls, microphone-active indication, permission messaging and transcript insertion target. Product adapters and customer-facing integration are not yet complete.

## Current implementation

The repository contains two Rust workspace crates. The separate candidate integration branch `integration/dictation-consolidation-2026-12-10` adds first-install language selection and model-pack security work; it is a review branch, not part of `main`.

- `brightdesk-voice-audio` — bounded audio storage, PCM conversion/downmixing, a preallocated single-producer/single-consumer (SPSC) hand-off ring, streaming resampling, backend-neutral device and capture contracts, a local Sonora `sonora-ns` noise-suppression stage, recognition-worker plumbing, coordinated dictation-session lifecycle, and speaking-rate measurement for the guided English acceptance procedure.
- `brightdesk-voice-core` — the provider-neutral local-recognition contract, including language tags, model capability checks, request and PCM validation, partial/final transcript segments, session completion and cancellation, and typed errors.

The audio pipeline is structured so that microphone callbacks perform bounded hand-off work while resampling and recognition work happen outside the callback. The SPSC ring is a preallocated atomic hand-off primitive. The separate `BoundedSampleBuffer` uses a non-blocking mutex; it is not lock-free and has not been approved as a real-time callback implementation.

The backend-neutral capture layer defines device discovery, supported input-configuration selection, explicit start/stop/cancel behavior, callback-state checks, error handling and capture-health diagnostics. Fake-backend tests exercise lifecycle and failure cases without opening real hardware. The original source PR #30 used CPAL 0.18.2 and targets an older capture-state interface; it remains preserved as history. The current-main port in draft PR #42 carries the CPAL 0.18.2 adapter and the callback-safety improvements onto the current capture/diagnostics design.

The recognition worker connects queued PCM to the provider-neutral recognizer session and handles resampling, optional local noise suppression, bounded scratch storage, finish and cancellation. The high-level dictation-session default is `Automatic`: one persistent Sonora `sonora-ns` 0.3.0 suppressor at the Low 6 dB level for 16 kHz mono recognition. It assembles 10 ms frames outside the capture callback, converts normalised float samples to/from Sonora's FloatS16 scale, and flushes the final partial frame on normal stop. Other recognition rates safely keep the original audio path. This is a conservative prototype, not a noise classifier or a guarantee of accurate recognition in every environment.

**These components are engineering foundations, not a working microphone-to-transcript feature yet.** The current tests use fake capture backends and test recognizers, including a no-op recognizer and scripted transcript fixtures. They do not demonstrate real speech recognition.

## What is not implemented or verified yet

The following work remains outstanding:

- A CPAL 0.18.2 adapter is in draft [PR #42](https://github.com/conz20/Brightdesk-Voice/pull/42). Its exact-head GitHub-hosted Ubuntu build, formatting, 234 workspace tests and Clippy have passed; no physical microphone capture or Windows/macOS/Linux hardware verification is available.
- Broader noise-processing coverage for recognition rates other than 16 kHz, and measured clean/noisy speech quality on real microphones.
- An environment classifier, dynamic suppression-strength selection, transient-specific suppression, Voice Isolation, automatic gain control and echo cancellation are not included in the current Sonora prototype.
- A production local speech-recognition adapter and approved model weights.
- Real microphone-permission, device enumeration, capture and shutdown tests on Windows, macOS and Linux.
- Measured recognition quality, latency, CPU/memory use and language-by-language acceptance results.
- Product adapters and user-interface integration in the ten Brightdesk products.
- Complete native dependency, licence, security, offline-build, installer and cross-platform release verification.

Do not treat a backend-neutral capture contract, a test recognizer, a language inventory entry or a candidate model as proof that dictation works.

## Audio and recognition design

The audio crate includes:

- Fixed-capacity sample storage with explicit capacity and overflow behavior.
- A preallocated SPSC ring with separate producer and consumer endpoints.
- PCM ingestion helpers for floating-point and signed 16-bit samples, including interleaved-to-mono conversion.
- A streaming mono resampler with retained filter/phase state across chunks.
- Device capability records and fail-closed discovery-snapshot construction.
- Input-format and sample-rate selection based only on advertised device capabilities.
- Capture and dictation-session state machines with explicit terminal states and cleanup.
- A recognition worker that drains bounded PCM blocks outside the capture callback.
- Speaking-rate measurements using the fixed 14-word guided English test phrase and the speaker's own normal-pace baseline.

The core crate defines the boundary a real local recognizer must implement. Its feature-gated no-op recognizer is test support only: it retains no audio, loads no model and emits no transcript. Scripted recognizers in tests return predetermined text to verify Unicode and transcript hand-off; they do not perform inference.

## Spoken-language identification and per-product settings

The first-install locale path and spoken-language identification solve different problems. The operating system's preferred language is only a setup suggestion; identifying the language a customer is actually speaking requires a production local recognizer or an approved local language-identification model.

The shared core contract already supports Automatic or explicitly Selected language, confidence-aware detection results and model-declared language-identification capabilities. No production recognizer/model is currently admitted or connected, so this API must not be described as working automatic speech detection yet.

The intended customer experience is to offer verified language-pack choices during first-install or first-run setup, allow the customer to install or skip, and reuse shared pack files across Brightdesk products. Each of the ten products must also have its own Settings → Dictation → Language controls. A customer's language preference in one product must not silently change the other nine, while approved pack files are shared and downloaded only once.

See [spoken-language identification and per-product settings](docs/SPEECH-LANGUAGE-IDENTIFICATION-AND-PER-PRODUCT-SETTINGS.md) and [implementation issue #48](https://github.com/conz20/Brightdesk-Voice/issues/48). The current research catalogue is not proof of working language support; no language is advertised until the exact model, locale, mode and platform pass acceptance.

## Language coverage and research data

Brightdesk-Voice is intended to support a broad range of spoken languages, locales, scripts and regional variants. Coverage is an active research and evaluation programme, not a current support claim.

The repository keeps three kinds of data separate:

- **Recognition catalogue:** `data/language-coverage.json` contains 363 distinct BCP 47 language-tag entries. 101 have upstream model-language claims and 262 are awaiting model evaluation. Model claims are not verified Brightdesk support.
- **Speech-corpus inventory:** `data/speech-corpus-inventory.json` records metadata for 340 distinct Common Voice locale identifiers across Scripted Speech v27.0 (295 locales) and Spontaneous Speech v5.0 (80 locales); 35 locale identifiers occur in both. The repository contains inventory metadata only, not recordings or transcripts.
- **Glottolog discovery data:** `data/glottolog-languoid-inventory.json` records the full 27,275-row Glottolog 5.4 languoid snapshot. The separate `data/global-language-inventory.json` is a focused projection containing 7,685 source-classified Spoken L1 Language records and 228 Sign Language records. These figures overlap and must not be added together. They are not an exhaustive world census or a recognition-support list.
- **Omnilingual research inventory:** `data/omnilingual-asr-language-candidates.json` records 1,672 source-specific language/script identifiers and model-specific research metrics. It does not contain assigned BCP 47 tags and does not establish Brightdesk recognition support. Keep it separate from the 363-entry BCP 47 catalogue.

Sign languages are a separate modality and are not microphone dictation. Missing identifiers are not invented, and no BCP 47 tag or recognition capability is inferred solely from a Glottolog record.

The catalogue, schemas, attribution, source-refresh scripts and validation tests are maintained in the repository. Inventory refreshes are explicit repository-maintenance tasks. Customer software must not download corpus media or fetch language catalogues from third parties at runtime.

See [Language coverage](docs/LANGUAGE-COVERAGE.md), [Global language inventory methodology](docs/GLOBAL-LANGUAGE-INVENTORY.md), and [Third-party notices](THIRD_PARTY_NOTICES.md). See [noise-suppression candidate research](docs/NOISE-SUPPRESSION-CANDIDATE-RESEARCH.md) for prototype limits and acceptance gaps.

## Runtime and model candidates

The following are engineering candidates, not integrated dependencies or approved customer resources:

- **CPAL 0.18.2** — the microphone/audio-device version selected for the engineering adapter. Draft PR #42 pins CPAL 0.18.2 with optional features disabled. Its Cargo-generated lockfile, Linux build, formatting, all 234 workspace tests and Clippy with warnings denied passed on GitHub-hosted Ubuntu in [workflow run #18](https://github.com/conz20/Brightdesk-Assets/actions/runs/48784462839). Full transitive/native dependency, licence/security, offline-build and physical-hardware checks remain outstanding. See the [CPAL 0.18.2 audit](docs/CPAL-0.18.2-CANDIDATE-AUDIT.md).
- **Sherpa-ONNX 2.0.4** — the current Rust ASR candidate, reviewed against the immutable 9 December release and exact source tag. The [2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md) records its Windows ARM64 static-link improvement and streaming punctuation option. Native-library licences, resolved dependencies, offline builds, packaging and model rights remain open. It is not integrated or admitted as a Brightdesk dependency. Sherpa 2.0.3 and 2.0.1 materials remain version-specific historical records.

Whisper `tiny.en`, multilingual Whisper, Qwen3-ASR and streaming model families are research candidates. Their language claims, model rights, conversion provenance, resource requirements, measured quality and offline delivery must be reviewed independently. The English-only `tiny.en` candidate is not a multilingual solution. A runtime's licence does not automatically grant rights to model weights or training data.

The [Sherpa-ONNX 2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md) and [2.0.4 Rust integration design](docs/SHERPA-ONNX-2.0.4-RUST-ASR-INTEGRATION-DESIGN.md), historical 2.0.3/2.0.1 records, and [model evaluation](docs/ASR-MODEL-CANDIDATE-EVALUATION.md) record the runtime, model, and admission evidence. The [cross-platform dictation design](docs/CROSS-PLATFORM-DICTATION-DESIGN.md) records the shared implementation and platform acceptance plan.

## Model-pack safety and native archives

Optional local model packs have a versioned manifest contract, schema and example in:

- [Model-pack manifest policy](docs/MODEL-PACK-MANIFEST.md)
- [Example metadata](data/model-pack.example.json)
- [Manifest schema](schemas/model-pack-manifest.schema.json)
- [Trusted Ed25519 keyring schema](schemas/model-pack-trusted-keyring.schema.json)
- [Model-pack validator](scripts/validate-model-pack.mjs)

The validator checks language claims, safe relative paths, duplicate paths, declared sizes, SHA-256 digests, provenance, licence gates, portable path safety and detached Ed25519 signatures against an explicitly trusted keyring. The candidate security work adds Unicode 15.1 full case-fold comparisons and safe-integer bounds to reduce cross-platform path collisions and JSON number ambiguity. Packs are optional and disabled by default. The checked-in example is metadata only and contains no model artifacts.

The historical [Sherpa 2.0.1 archive inventory](data/sherpa-onnx-2.0.1-native-archives.json) and [2.0.1 verifier](scripts/verify-sherpa-native-archive.mjs) remain version-specific and unchanged. For Sherpa 2.0.4, a separate [twelve-record static/shared archive manifest](data/sherpa-onnx-2.0.4-native-archives.json) and [version-specific verifier](scripts/verify-sherpa-onnx-2.0.4-native-archive.mjs) cover six desktop targets, with 20 focused regression tests. All twelve filename, size and SHA-256 records were cross-checked against the official GitHub Releases API metadata. Brightdesk has not independently downloaded and hashed the archives, reviewed their extracted native contents/licences, or admitted the runtime. The [2.0.4 verification guide](docs/SHERPA-ONNX-2.0.4-NATIVE-ARCHIVE-VERIFICATION.md) explains the local-only check. The v2.0.3 and v2.0.1 manifests/verifiers remain version-specific historical records. Neither verifier downloads, extracts or installs archives, and a digest match is not licence or redistribution approval.

No speech-model weights or Sherpa native archive binaries are committed to this repository. Runtime model delivery must remain Brightdesk-controlled and local; evidence URLs in manifests are not download instructions.

## Privacy and operating requirements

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

## Toolchains and verification

The repository pins:

- Rust toolchain: **1.100.1** (workspace minimum Rust version: 1.91, required by the pinned `sonora-ns` 0.3.0 dependency).
- Node.js: **26.15.0 LTS**.

Run the checks with those exact toolchains:

```bash
npm run check
cargo fmt --all -- --check
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

The repository's private GitHub Actions workflow uses standard GitHub-hosted Ubuntu, read-only permissions and pinned actions. It is manual-only, defaults to no execution, and requires owner confirmation that included Actions compute is available. The public Brightdesk Assets validation harness can run the exact PR revision on public hosted runners without using private Actions compute. Linux checks do not prove macOS hardware, microphone capture or cross-platform acceptance.

**Verification status — 12 December 2026:** current `main` contains the shared audio/recognition foundations; dictation integration work remains unmerged. Draft PR #40's exact head `4ac5e1f961e6896ac6da8933b13260abd1b64747` passed [GitHub-hosted workflow run #11](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787183406): language/model-pack validators, **192 Node tests**, Rust formatting, **234 Rust tests across 16 suites**, and Clippy with warnings denied. Draft PR #42's exact head `176c2609670d3b4219b5b8e157d2d4797b4a8e19` passed [GitHub-hosted workflow run #19](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787408828): Cargo-generated CPAL 0.18.2 lockfile, Rust formatting, **234 Rust tests across 14 suites**, and Clippy with warnings denied. Restacked PR #47's exact source head `6e75d5292096339724257d906c63b49671b4b69c` passed [hosted validation run #48793865363](https://github.com/conz20/Brightdesk-Assets/actions/runs/48793865363): `npm run check` (**192 passed, 0 failed**), repository workflow-security policy, Cargo lockfile regeneration/committed-lock comparison, Rust formatting, **266 Rust tests passed / 0 failed / 0 ignored across 19 suites**, and Clippy with warnings denied using Rust 1.100.1. The same exact source head then passed [the minimum-version validation run #48794063956](https://github.com/conz20/Brightdesk-Assets/actions/runs/48794063956), including Rust formatting, full locked workspace tests and Clippy with warnings denied on both **Rust 1.91.0** (the declared minimum) and **Rust 1.100.1**. Both PR #47 validation runs used GitHub-hosted Ubuntu and a short-lived read-only token scoped to Brightdesk-Voice; they made no changes to this repository. They are external hosted validations recorded here, not native status checks attached to this private PR's checks panel.

PR #47 is based on PR #40 and carries the one-button Off/Starting/Listening/Stopping lifecycle, recognizer-reported terminal-timeout plumbing, non-fatal audio-quality findings, the literal-first `en-AU` spoken-command parser prototype, and the Sonora noise-suppression prototype. It does **not** contain PR #42's CPAL microphone adapter, which remains a separate draft based on `main`. Original PR #44 is retained for provenance and must not be merged independently.

The declared Rust minimum **1.91.0 is now verified on GitHub-hosted Linux**, but the compatibility policy still needs reconciliation: `AGENTS.md` documents **1.88** and says not to raise the MSRV without compatibility review and approval. The current workspace's 1.91 minimum is required by the pinned `sonora-ns` 0.3.0 dependency; upstream Sonora documents the same MSRV. This run proves the current source works at 1.91 on Linux, not that it works at 1.88 and not that an owner policy change has been approved. Decide whether to approve 1.91 and align `AGENTS.md`, or retain 1.88 and replace/re-qualify the dependency before considering the branch ready.

Automated validation does not make dictation customer-ready. No production local recognizer/model is admitted; no production recognizer emits the terminal automatic-timeout event; the 363-entry BCP 47 catalogue still has zero `verified` or `usable-with-limitations` languages; and the 1,672-entry Omnilingual inventory is research metadata only. PR #47's command parser remains isolated and uncalibrated, and its fixed Low 6 dB, 16 kHz mono noise stage has not passed real-audio quality benchmarking. PR #42's capture adapter still needs dependency/licence/security and offline-build admission plus physical microphone acceptance on Windows, macOS and Linux. No native/Electron bridge, Pages transcript insertion adapter, or integrations for the ten products are complete. PRs #40, #42 and #47 remain open, draft and unmerged; `main` is unchanged.

## Contributing and shared-product integration

Brightdesk-Voice is the single shared engineering home for dictation and voice-input capabilities used by the ten Brightdesk products. New shared capture, recognition, language, accessibility, privacy, security, testing and documentation work belongs here first; product-specific controls and text insertion remain in the owning product repositories.

### Contribution areas

- **Audio capture:** microphone discovery and selection, platform permissions, bounded capture, format conversion, resampling, device loss and safe shutdown.
- **Speech recognition:** provider-neutral local recognition, model admission, partial/final transcripts, cancellation and resource limits.
- **Language support:** language and locale selection, script preservation, dialect evaluation, confidence handling and evidence-based support status.
- **Dictation experience:** one-button session lifecycle, safe literal-first dictation, punctuation/formatting and command prototypes, correction workflows and accessible status/error messaging. The [spoken-command design](docs/VOICE-COMMANDS-DESIGN.md) records the intended behavior; restacked PR #47 contains a limited `en-AU` parser prototype only, not a shipped or recognizer-connected command feature.
- **Product integration:** one stable shared API and thin adapters for Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace.
- **Trust and delivery:** offline operation, model/dependency provenance, licence and security review, reproducible builds, platform acceptance and documentation.

### Active integration work — 12 December 2026

Two current-`main`-based draft pull requests separate the shared dictation work into reviewable areas:

- [PR #40 — language selection and model-pack security](https://github.com/conz20/Brightdesk-Voice/pull/40) consolidates first-install system-language preferences, metadata-only approved model selection, the variant-preserving research inventory, Unicode-safe model-pack paths and safe-integer validation. Its exact-head hosted checks passed in run #10: **192 Node tests and 234 Rust tests**, language/model-pack validation, rustfmt and Clippy. Licence/provenance and model admission gates remain open.
- [PR #42 — CPAL microphone adapter and callback safety](https://github.com/conz20/Brightdesk-Voice/pull/42) carries the CPAL 0.18.2 adapter and callback-safety improvements from source [PR #30](https://github.com/conz20/Brightdesk-Voice/pull/30) onto current `main`, retaining main's counter updates while adding combined atomic diagnostics and in-flight callback shutdown safeguards. Its exact-head GitHub-hosted Ubuntu validation passed with a Cargo-generated lockfile, Rust formatting, 234 workspace tests (0 failures) and Clippy with warnings denied. This does not replace physical microphone, offline-build, dependency/licence/security or Windows/macOS/Linux hardware acceptance.

- [PR #47 — restacked one-button dictation session and noise prototype](https://github.com/conz20/Brightdesk-Voice/pull/47) carries the Off/Starting/Listening/Stopping button lifecycle, recognizer-reported terminal-timeout plumbing, non-fatal audio-quality feedback, and the constrained `en-AU` command-parser prototype on the latest #40 base. The original #44 head passed exact-head hosted run #16 (formatting, 266 Rust tests across 19 suites, and Clippy with warnings denied), but that result does **not** validate the new #47 head; no run/status checks are available for the restacked head yet. Sonora `sonora-ns` 0.3.0 remains a conservative 16 kHz mono prototype. No production recognizer emits the timeout event, and no product UI/bridge or transcript insertion is delivered.

The original source PRs #30, #37 and #28 remain open/draft to preserve their work and history. Original PR #44 is also retained unchanged as provenance; do not merge it separately from successor PR #47. PR #40 and PR #42 have successful exact-head GitHub-hosted Linux verification. Original #44 run #16 passed, but successor #47 still needs its own exact-head checks. No microphone hardware, production local ASR model or product adapter is verified. See [Integration status](docs/INTEGRATION-STATUS.md).

### Contribution and acceptance rules

1. Put shared dictation-engine work in this repository; do not create another Voice product or duplicate the engine inside each product.
2. Record the purpose, affected crate/API, product consumers, tests, platform evidence, privacy impact and remaining limitations for each contribution.
3. Add a test for each new behavior. Run the repository's pinned Node and Rust checks on the exact proposed commit; report blocked or unexecuted checks as **not verified**, never as passing.
4. Keep microphone capture user-initiated and visibly active. Audio remains transient and bounded in memory; never log, upload or persist customer audio or dictated text by default.
5. Do not add cloud recognition, telemetry, subscriptions, third-party runtime downloads, paid runners or a dependency on a personal computer.
6. Do not claim a language, operating system or product integration is supported until its own recognition-quality, lifecycle, privacy and platform acceptance evidence exists.
7. Keep customer-facing UI and insertion behavior in the ten product repositories. Record each product adapter's API version and integration/test status here so shared changes can be coordinated without creating duplicate work.

### Current delivery position

The shared audio and recognition contracts, bounded worker/session foundations, language research inventories and model-pack validation tools are present on `main`. Draft PR #40 and PR #42 have passed their recorded exact-head hosted checks. Original PR #44's 266-test hosted pass is preserved as historical evidence; successor PR #47 is now restacked on latest #40 but requires its own exact-head checks. No production local recognizer/model, verified recognition languages, completed voice-command implementation, native product bridge, ten product adapters, or Windows/macOS/Linux physical microphone acceptance is complete.

## Repository guide

- [Architecture](ARCHITECTURE.md)
- [Cross-platform dictation design and acceptance](docs/CROSS-PLATFORM-DICTATION-DESIGN.md)
- [Shared product-facing dictation API](docs/DICTATION-PRODUCT-API.md)
- [Spoken-command and formatting design](docs/VOICE-COMMANDS-DESIGN.md)
- [Sherpa-ONNX 2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md)
- [Sherpa-ONNX 2.0.4 Rust integration design](docs/SHERPA-ONNX-2.0.4-RUST-ASR-INTEGRATION-DESIGN.md)
- [Sherpa-ONNX 2.0.4 native archive verification](docs/SHERPA-ONNX-2.0.4-NATIVE-ARCHIVE-VERIFICATION.md)
- [Threat model](docs/THREAT-MODEL.md)
- [Dependency and licence policy](docs/DEPENDENCY-AND-LICENCE-POLICY.md)
- [Model and dependency provenance](docs/MODEL-AND-DEPENDENCY-PROVENANCE.md)
- [Roadmap](docs/ROADMAP.md)
- [Benchmarking method](docs/BENCHMARKING.md)
- [Audio buffer contract](docs/AUDIO-BUFFER-CONTRACT.md)
- [Device discovery and capture](docs/AUDIO-DEVICE-DISCOVERY.md)
- [Device catalogue contract](docs/DEVICE-CATALOG-CONTRACT.md)
- [Recognition contract](docs/RECOGNITION-CONTRACT.md)
- [Recognition worker](docs/RECOGNITION-WORKER.md)
- [Dictation-session lifecycle](docs/DICTATION-SESSION.md)
- [English microphone acceptance procedure](docs/ENGLISH-MICROPHONE-ACCEPTANCE.md)
- [CPAL 0.18.2 candidate audit](docs/CPAL-0.18.2-CANDIDATE-AUDIT.md)
- [Sherpa native archive verification](docs/SHERPA-NATIVE-ARCHIVE-VERIFICATION.md)
- [Third-party notices](THIRD_PARTY_NOTICES.md)
- [First-install language detection](docs/FIRST-INSTALL-LANGUAGE-DETECTION.md)
- [Omnilingual ASR candidate inventory](docs/OMNILINGUAL-ASR-CANDIDATE-INVENTORY.md)
- [Integration status](docs/INTEGRATION-STATUS.md)

## Release status

Brightdesk-Voice is active engineering infrastructure. The backend-neutral audio and recognition foundations, language research data and model-resource validation tooling are in the repository. A real microphone adapter, production local recognizer, product integrations, successful CI, platform acceptance and customer packaging are not yet complete.

Do not describe dictation as working or customer-ready until those checks and integrations have passed.
