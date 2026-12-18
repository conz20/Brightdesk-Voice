# Brightdesk-Voice

> **Portfolio contract:** This repository follows the [Brightdesk Portfolio Charter](https://github.com/conz20/Brightdesk-suite/blob/main/docs/architecture/BRIGHTDESK_PORTFOLIO_CHARTER.md) alongside its repository-specific requirements.


**Role:** shared local voice and dictation infrastructure for Brightdesk  
**Status:** active engineering; implementation and verification in progress  
**Release:** not approved for customer use  
**Updated:** 19 December 2026

Brightdesk-Voice is the shared speech foundation for the ten approved Brightdesk products. Its intended customer capability is **on-device speech-to-text dictation**: a person starts microphone capture, speech is recognised locally, and the resulting text is returned to the product they are using.

Voice is engineering infrastructure, not an eleventh Brightdesk product.

## Shared local-work boundary

Voice remains the owner of microphone capture, bounded audio buffers, recognition sessions and speech-worker cancellation. The Suite's [local media and background-work architecture](https://github.com/conz20/Brightdesk-suite/blob/main/docs/architecture/LOCAL_MEDIA_AND_BACKGROUND_WORK.md) provides the portfolio-level job and privacy boundary; it does not replace Voice's audio-specific contracts or authorise remote audio generation/provider code. See the [repository hand-off map](https://github.com/conz20/Brightdesk-suite/blob/main/docs/architecture/REPOSITORY_HANDOFF_MAP.md).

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

The repository contains two Rust workspace crates:

- `brightdesk-voice-audio` — bounded audio storage, PCM conversion/downmixing, a preallocated single-producer/single-consumer (SPSC) hand-off ring, streaming resampling, backend-neutral device and capture contracts, recognition-worker plumbing, coordinated dictation-session lifecycle, and speaking-rate measurement for the guided English acceptance procedure. The current integration branch adds a CPAL 0.18.2 device adapter and links the session lifecycle to one Dictation-button activation; both remain in draft PRs pending exact-head verification.
- `brightdesk-voice-core` — the provider-neutral local-recognition contract, including language tags, model capability checks, request and PCM validation, partial/final transcript segments, session completion and cancellation, and typed errors.

The audio pipeline is structured so that microphone callbacks perform bounded hand-off work while resampling and recognition work happen outside the callback. The SPSC ring is a preallocated atomic hand-off primitive. The separate `BoundedSampleBuffer` uses a non-blocking mutex; it is not lock-free and has not been approved as a real-time callback implementation.

The backend-neutral capture layer defines device discovery, supported input-configuration selection, explicit start/stop/cancel behavior, callback-state checks, error handling and capture-health diagnostics. Fake-backend tests exercise lifecycle and failure cases without opening real hardware.

The recognition worker connects queued PCM to the provider-neutral recognizer session and handles resampling, bounded scratch storage, finish and cancellation. The coordinated dictation session owns the capture and worker lifecycles together. In the current integration branch, the same session also owns Off/Starting/Listening/Stopping state and provides one activate_button() operation for start and stop; product buttons and native bridge handlers are still unimplemented.

The draft integration branch also adds a dependency-free host-controller prototype in `packages/bridge-contract/host-controller.mjs`. It reserves one session per trusted window, validates and routes typed events only to that window, and handles startup cancellation and window destruction. It is not registered with Electron IPC, does not connect to Rust, and does not yet control a real microphone. See [the host-controller implementation and remaining integration gates](docs/DICTATION-HOST-CONTROLLER.md) and [draft PR #58](https://github.com/conz20/Brightdesk-Voice/pull/58).

**These components are engineering foundations, not a working microphone-to-transcript feature yet.** The current tests use fake capture backends and test recognizers, including a no-op recognizer and scripted transcript fixtures. They do not demonstrate real speech recognition.

## What is not implemented or verified yet

The following work remains outstanding:

- Physical microphone permission, device enumeration, capture and shutdown acceptance on Windows, macOS and Linux.
- A production local speech-recognition adapter and approved model weights.
- Measured recognition quality, latency, CPU/memory use and language-by-language acceptance results.
- Product adapters and user-interface integration in the ten Brightdesk products.
- Production Electron main/preload IPC registration, exact sender-frame/origin validation, Rust/native transport, and connection of the shared host to a real capture/recognition session.
- Complete native dependency, licence, security, offline-build, installer and cross-platform release verification.

Do not treat a backend-neutral capture contract, a test recognizer, a language inventory entry or a candidate model as proof that dictation works.

## Dictation control prototypes

The shared core also contains a single-button lifecycle state model and a literal-first, allowlisted `en-AU` spoken-command proposal parser. These are provider-neutral Rust prototypes with focused tests, not product UI or a working microphone-to-text feature. They cannot operate the microphone or edit product content. See [Dictation control prototypes](docs/DICTATION-CONTROL-PROTOTYPES.md).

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

## Language coverage and research data

Brightdesk-Voice is intended to support a broad range of spoken languages, locales, scripts and regional variants. Coverage is an active research and evaluation programme, not a current support claim.

The repository keeps three kinds of data separate:

- **Recognition catalogue:** `data/language-coverage.json` contains 363 distinct BCP 47 language-tag entries. 101 have upstream model-language claims and 262 are awaiting model evaluation. Model claims are not verified Brightdesk support.
- **Speech-corpus inventory:** `data/speech-corpus-inventory.json` records metadata for 340 distinct Common Voice locale identifiers across Scripted Speech v27.0 (295 locales) and Spontaneous Speech v5.0 (80 locales); 35 locale identifiers occur in both. The repository contains inventory metadata only, not recordings or transcripts.
- **Glottolog discovery data:** `data/glottolog-languoid-inventory.json` records the full 27,275-row Glottolog 5.4 languoid snapshot. The separate `data/global-language-inventory.json` is a focused projection containing 7,685 source-classified Spoken L1 Language records and 228 Sign Language records. These figures overlap and must not be added together. They are not an exhaustive world census or a recognition-support list.

Sign languages are a separate modality and are not microphone dictation. Missing identifiers are not invented, and no BCP 47 tag or recognition capability is inferred solely from a Glottolog record.

The catalogue, schemas, attribution, source-refresh scripts and validation tests are maintained in the repository. Inventory refreshes are explicit repository-maintenance tasks. Customer software must not download corpus media or fetch language catalogues from third parties at runtime.

See [Language coverage](docs/LANGUAGE-COVERAGE.md), [Global language inventory methodology](docs/GLOBAL-LANGUAGE-INVENTORY.md), and [Third-party notices](THIRD_PARTY_NOTICES.md).

## Runtime and model candidates

The following are engineering candidates, not integrated dependencies or approved customer resources:

- **CPAL 0.18.2** — pinned in `brightdesk-voice-audio` and connected to the existing bounded capture/SPSC lifecycle in the current integration change. Its Cargo lockfile was generated with Rust/Cargo 1.100.1. The same adapter source passed Linux GitHub-hosted formatting, 234 Rust tests and Clippy with warnings denied (Brightdesk-Assets run [#19](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787408828)). That run verified the source branch, not this current-main port. The full transitive/native licence and security review, network-blocked build, exact-head rerun, and physical Windows/macOS/Linux microphone acceptance remain outstanding. See the [CPAL adapter guide](docs/CPAL-0.18.2-MICROPHONE-ADAPTER.md).
- **Sherpa-ONNX 2.0.4** — the current Rust ASR runtime candidate, not admitted. Its wrapper/sys crates declare Apache-2.0, but its build script may download native archives unless a verified local archive/library directory is supplied. The complete native/dependency licence and security review, offline build, target packaging and model rights remain open. See the [v2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md). The v2.0.3 and v2.0.1 reviews are historical.
- **Moonshine Tiny English** — a separate MIT-licensed English utterance-model candidate recorded from the current Pages prototype. It is not a multilingual model, has no verified en-AU quality result and is not approved for Voice distribution; see the [model candidate review](docs/MOONSHINE-TINY-EN-MODEL-CANDIDATE-REVIEW.md).

Whisper `tiny.en`, multilingual Whisper, Qwen3-ASR and streaming model families are research candidates. Their language claims, model rights, conversion provenance, resource requirements, measured quality and offline delivery must be reviewed independently. The English-only `tiny.en` candidate is not a multilingual solution. A runtime's licence does not automatically grant rights to model weights or training data.

The [Sherpa-ONNX 2.0.3 candidate audit](docs/SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md), [historical 2.0.1 integration sketch](docs/SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md), and [model evaluation](docs/ASR-MODEL-CANDIDATE-EVALUATION.md) record the runtime, model, and admission evidence. The [cross-platform dictation design](docs/CROSS-PLATFORM-DICTATION-DESIGN.md) records the shared implementation and platform acceptance plan.

## Model-pack safety and native archives

Optional local model packs have a versioned manifest contract, schema and example in:

- [Model-pack manifest policy](docs/MODEL-PACK-MANIFEST.md)
- [Example metadata](data/model-pack.example.json)
- [Manifest schema](schemas/model-pack-manifest.schema.json)
- [Trusted Ed25519 keyring schema](schemas/model-pack-trusted-keyring.schema.json)
- [Model-pack validator](scripts/validate-model-pack.mjs)

The validator checks language claims, safe relative paths, duplicate paths, declared sizes, SHA-256 digests, provenance, licence gates, file-path safety and detached Ed25519 signatures against an explicitly trusted keyring. Packs are optional and disabled by default. The checked-in example is metadata only and contains no model artifacts.

The [Sherpa native archive inventory](data/sherpa-onnx-2.0.1-native-archives.json) records six desktop target candidates and their upstream release sizes and SHA-256 digests. The [archive verifier](scripts/verify-sherpa-native-archive.mjs) checks a pre-provisioned local archive against that metadata. It does not download, extract or install archives. These records do not by themselves approve redistribution or clear the licences of the native libraries inside an archive.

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

- Rust toolchain: **1.100.1** (workspace minimum Rust version: 1.88).
- Node.js: **26.14.0 LTS**.

Run the checks with those exact toolchains:

```bash
npm run check
cargo fmt --all -- --check
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

The repository's private GitHub Actions workflow uses standard GitHub-hosted Ubuntu, read-only permissions and pinned actions. It is manual-only, defaults to no execution, and requires owner confirmation that included Actions compute is available. The public Brightdesk Assets validation harness can run the exact PR revision on public hosted runners without using private Actions compute. Linux checks do not prove macOS hardware, microphone capture or cross-platform acceptance.

**Verification status — reviewed 18 December 2026:** the Rust test suite on the current CPAL integration branch has not yet been rerun on its exact head. The imported CPAL adapter, capture source, module export and Cargo lockfile have the same Git blob hashes as the PR #42 source that passed [Brightdesk-Assets hosted run #19](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787408828) using Rust/Cargo 1.100.1 on GitHub-hosted Linux: formatting passed, 234 tests passed with 0 failures, and Clippy passed with warnings denied. The current branch additionally preserves the MIT package metadata; it requires its own exact-head verification. Physical microphone tests, full target-specific/transitive licence and security review, a network-blocked offline build, model integration, measured language quality and the ten product adapters remain outstanding. No customer-ready dictation feature is claimed.

## Contributing and shared-product integration

Brightdesk-Voice is the single shared engineering home for dictation and voice-input capabilities used by the ten Brightdesk products. New shared capture, recognition, language, accessibility, privacy, security, testing and documentation work belongs here first; product-specific controls and text insertion remain in the owning product repositories.

### Contribution areas

- **Audio capture:** microphone discovery and selection, platform permissions, bounded capture, format conversion, resampling, device loss and safe shutdown.
- **Speech recognition:** provider-neutral local recognition, model admission, partial/final transcripts, cancellation and resource limits.
- **Language support:** language and locale selection, script preservation, dialect evaluation, confidence handling and evidence-based support status.
- **Dictation experience:** punctuation and formatting commands, correction workflows, hands-free controls and accessible status/error messaging. These remain planned until implemented and tested.
- **Product integration:** one stable shared API and thin adapters for Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace.
- **Trust and delivery:** offline operation, model/dependency provenance, licence and security review, reproducible builds, platform acceptance and documentation.

### Active integration work — 18 December 2026

The current CPAL port is being reviewed in a fresh branch based directly on the latest `main`:

- [PR #55 — current-main CPAL 0.18.2 integration](https://github.com/conz20/Brightdesk-Voice/pull/55): carries the CPAL source, exact Cargo-generated lockfile and callback-safety changes from the tested PR #42 onto the current baseline. The current-main port preserves MIT package metadata and the approved Node.js 26.14.0 / Rust 1.100.1 toolchain. It requires its own exact-head test rerun.
- [PR #42 — original current-main CPAL source port](https://github.com/conz20/Brightdesk-Voice/pull/42): retained as source/history. Its exact source head passed hosted Linux formatting, 234 Rust tests and Clippy with warnings denied; it did not receive physical microphone testing.
- [PR #37 — first-install language selection and language inventory](https://github.com/conz20/Brightdesk-Voice/pull/37): system-language preference handling, safe local model selection and the variant-preserving language candidate inventory. Its branch records zero verified recognition languages; automatic model selection must therefore remain unavailable until evidence changes.
- [PR #28 — model-pack and numeric validation hardening](https://github.com/conz20/Brightdesk-Voice/pull/28): portable path validation, Unicode case-folding and safe-integer validation.

Do not merge PR #30 or PR #42 separately from the new current-main port. The language and model-pack branches also remain separate review work; do not merge stale branches wholesale. The current CPAL port is not yet customer-ready: full transitive/native licence and security review, a network-blocked build, Windows/macOS/Linux microphone hardware acceptance, a production local recognizer/model and all ten product adapters remain outstanding.

### Contribution and acceptance rules

1. Put shared dictation-engine work in this repository; do not create another Voice product or duplicate the engine inside each product.
2. Record the purpose, affected crate/API, product consumers, tests, platform evidence, privacy impact and remaining limitations for each contribution.
3. Add a test for each new behavior. Run the repository's pinned Node and Rust checks on the exact proposed commit; report blocked or unexecuted checks as **not verified**, never as passing.
4. Keep microphone capture user-initiated and visibly active. Audio remains transient and bounded in memory; never log, upload or persist customer audio or dictated text by default.
5. Do not add cloud recognition, telemetry, subscriptions, third-party runtime downloads, paid runners or a dependency on a personal computer.
6. Do not claim a language, operating system or product integration is supported until its own recognition-quality, lifecycle, privacy and platform acceptance evidence exists.
7. Keep customer-facing UI and insertion behavior in the ten product repositories. Record each product adapter's API version and integration/test status here so shared changes can be coordinated without creating duplicate work.

### Current delivery position

The shared audio and recognition contracts, bounded worker/session foundations, language research inventories, model-pack validation tools, and a dependency-free V1 bridge payload/event validator with per-session lifecycle checks are present in the current integration branch. The CPAL adapter and first-install language work are on draft branches. A production local recognizer/model, verified recognition languages, finished voice-command behavior, native product bridge, all ten product adapters, successful exact-head CI and Windows/macOS/Linux hardware acceptance are **not yet verified as complete**.

## Licensing

Original Brightdesk-authored source code, tests, scripts, schemas, configuration
and project documentation in this repository are licensed under the MIT License,
subject to [LICENSE-SCOPE.md](LICENSE-SCOPE.md) and the standard terms in
[LICENSE](LICENSE). The Rust crates and private Node catalogue-tools package
also declare MIT package metadata. Third-party datasets,
dependencies, models, native libraries and other separately noticed material
retain their own terms; see [licence scope](LICENSE-SCOPE.md), [Third-party notices](THIRD_PARTY_NOTICES.md) and
the [dependency and licence policy](docs/DEPENDENCY-AND-LICENCE-POLICY.md).
The MIT licence does not grant rights to the archived
`storytold/realtime-voice-conversion` project or its contents.

- [Brightdesk integration compatibility review](docs/BRIGHTDESK-INTEGRATION-COMPATIBILITY-REVIEW.md)
- [Ten-product shared Voice integration audit](docs/TEN-PRODUCT-INTEGRATION-AUDIT.md)

## Repository guide

- [Architecture](ARCHITECTURE.md)
- [Realtime voice-conversion reference review](docs/REALTIME-VOICE-CONVERSION-REFERENCE-REVIEW.md)
- [Cross-platform dictation design and acceptance](docs/CROSS-PLATFORM-DICTATION-DESIGN.md)
- [Shared product-facing dictation API](docs/DICTATION-PRODUCT-API.md)
- [V1 bridge contract validator](packages/bridge-contract/README.md)
- [Sherpa-ONNX 2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md)
- [Moonshine Tiny English model candidate review](docs/MOONSHINE-TINY-EN-MODEL-CANDIDATE-REVIEW.md)
- [Historical Sherpa-ONNX 2.0.3 audit](docs/SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md)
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
- [CPAL candidate audit](docs/CPAL-0.18.2-CANDIDATE-AUDIT.md)
- [Sherpa native archive verification](docs/SHERPA-NATIVE-ARCHIVE-VERIFICATION.md)
- [Third-party notices](THIRD_PARTY_NOTICES.md)

## Release status

Brightdesk-Voice is active engineering infrastructure. The backend-neutral audio and recognition foundations, language research data and model-resource validation tooling are in the repository. A real microphone adapter, production local recognizer, product integrations, successful CI, platform acceptance and customer packaging are not yet complete.

Do not describe dictation as working or customer-ready until those checks and integrations have passed.
