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

**Verification status — latest fully green native-host run:** commit `a75fd6aeef724100d7deaf5b9d73892964fe6daf` passed Node.js 26.14.0 checks, both Rust workspaces' formatting/tests, Clippy with warnings denied and the offline Linux native-host release build in [run #50390969799](https://github.com/conz20/Brightdesk-Voice/actions/runs/50390969799). The following commit changed only three TypeScript declaration files; its newer run completed Node validation and Rust tests but was cancelled during Clippy by a concurrent branch update. PR #61 remains draft. No full exact-head run exists after that type-only change.

## Current implementation

The repository contains two Rust workspace crates:

- `brightdesk-voice-audio` — bounded audio storage, PCM conversion/downmixing, a preallocated single-producer/single-consumer (SPSC) hand-off ring, streaming resampling, backend-neutral device and capture contracts, recognition-worker plumbing, coordinated dictation-session lifecycle, and speaking-rate measurement for the guided English acceptance procedure. The stacked integration branch adds a CPAL 0.18.2 device adapter and links the session lifecycle to one Dictation-button activation. The latest exact-head Linux workflow passed the shared and native-host test suites, Clippy and release build; real hardware and non-Linux acceptance remain open.
- `brightdesk-voice-core` — the provider-neutral local-recognition contract, including language tags, model capability checks, request and PCM validation, partial/final transcript segments, session completion and cancellation, and typed errors.

The audio pipeline is structured so that microphone callbacks perform bounded hand-off work while resampling and recognition work happen outside the callback. The SPSC ring is a preallocated atomic hand-off primitive. The separate `BoundedSampleBuffer` uses a non-blocking mutex; it is not lock-free and has not been approved as a real-time callback implementation.

The backend-neutral capture layer defines device discovery, supported input-configuration selection, explicit start/stop/cancel behavior, callback-state checks, error handling and capture-health diagnostics. Fake-backend tests exercise lifecycle and failure cases without opening real hardware.

The recognition worker connects queued PCM to the provider-neutral recognizer session and handles resampling, bounded scratch storage, finish and cancellation. The coordinated dictation session owns the capture and worker lifecycles together. In the current integration stack, the same session also owns Off/Starting/Listening/Stopping state and provides one activate_button() operation for start and stop. The draft integration package adds a fixed-channel Electron main/preload bridge, a bounded local native-process client, a transcript insertion lease API, and a Rust JSON-lines native-host prototype with CPAL input-device enumeration. Those bridge/runtime changes passed exact-head Linux CI in PR #61, but remain under draft review and must not be treated as customer-ready.

**These components are engineering foundations, not a working microphone-to-transcript feature yet.** The current tests use fake capture backends and test recognizers, including a no-op recognizer and scripted transcript fixtures. They do not demonstrate real speech recognition.

## What is not implemented or verified yet

The following work remains outstanding:

- Physical microphone permission, real-device capture and shutdown acceptance on Windows, macOS and Linux. Linux CPAL device-enumeration code is compiled and tested in CI; real hardware interaction is not.
- A production local speech-recognition adapter and approved model weights.
- Measured recognition quality, latency, CPU/memory use and language-by-language acceptance results.
- Product adapters and user-interface integration in the ten Brightdesk products.
- Complete native dependency, licence, security, offline-build, installer and cross-platform release verification.

Do not treat a backend-neutral capture contract, a test recognizer, a language inventory entry or a candidate model as proof that dictation works.

## Native process and Electron bridge prototype

The shared `@brightdesk/voice` package now contains fixed V1 IPC channel names, a narrow `contextBridge` API, a trusted main-process session owner, a bounded JSON-lines child-process adapter and a product-owned transcript insertion lease. The native Rust executable can enumerate input devices through CPAL and returns bounded device metadata.

The native process deliberately returns `model-unavailable` for every valid Start request. It does not open the microphone, start `DictationSession`, load a recognizer or emit transcript events. The bridge package is therefore an integration foundation, not a working dictation feature. Keep product buttons hidden/disabled until a reviewed offline recognizer/model, actual native capture and the product's insertion adapter pass end-to-end tests.

See [the native-host protocol](docs/NATIVE-HOST-JSONL-PROTOCOL.md), [package integration guide](docs/BRIGHTDESK-VOICE-PACKAGE-INTEGRATION.md), and [native-host CI evidence](docs/NATIVE-HOST-CI-VERIFICATION.md).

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

- **CPAL 0.18.2** — pinned in `brightdesk-voice-audio` and connected to the existing bounded capture/SPSC lifecycle in the current integration change. Its Cargo lockfile was generated with Rust/Cargo 1.100.1. The same adapter source passed Linux GitHub-hosted formatting, 234 Rust tests and Clippy with warnings denied (Brightdesk-Assets run [#19](https://github.com/conz20/Brightdesk-Assets/actions/runs/48787408828)). That run verified the source branch, not this current-main port. The current integration stack passed exact-head Linux checks in PR #61; full transitive/native licence review and physical microphone acceptance on Windows, macOS and Linux remain outstanding. See the [CPAL adapter guide](docs/CPAL-0.18.2-MICROPHONE-ADAPTER.md).
- **Sherpa-ONNX 2.0.4** — an alternative Rust ASR runtime candidate, not selected or admitted. Its wrapper/sys crates declare Apache-2.0, but its build script may download native archives unless verified local archive/library directories are supplied. Full native/dependency licence and security review, offline build, target packaging and model rights remain open. See the [v2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md).
- **Moonshine Voice v0.1.6** — the preferred *streaming* ASR candidate set for a controlled live-dictation prototype. Streaming models are MIT-licensed, but native binaries, dependencies and model packs are not yet admitted; Australian-English quality is unverified and some platforms lack prebuilt binaries. See the [v0.1.6 candidate review](docs/MOONSHINE-VOICE-STREAMING-V0.1.6-CANDIDATE-REVIEW.md). The older Moonshine Tiny English utterance model remains a historical comparison only; see its [original review](docs/MOONSHINE-TINY-EN-MODEL-CANDIDATE-REVIEW.md).

Whisper `tiny.en`, multilingual Whisper and Qwen3-ASR remain alternative research candidates. Their language claims, model rights, conversion provenance, resource requirements, measured quality and offline delivery must be reviewed independently. The English-only `tiny.en` candidate is not a multilingual solution. A runtime's licence does not automatically grant rights to model weights or training data.

The [Moonshine Voice v0.1.6 streaming candidate review](docs/MOONSHINE-VOICE-STREAMING-V0.1.6-CANDIDATE-REVIEW.md) records the current leading live-ASR candidate, model licence boundaries, prebuilt architecture gaps, native C API and offline model-pack admission gates. It does not approve or bundle the upstream runtime or models. The [Sherpa-ONNX 2.0.3 candidate audit](docs/SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md), [historical 2.0.1 integration sketch](docs/SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md), and [model evaluation](docs/ASR-MODEL-CANDIDATE-EVALUATION.md) record the runtime, model, and admission evidence. The [cross-platform dictation design](docs/CROSS-PLATFORM-DICTATION-DESIGN.md) records the shared implementation and platform acceptance plan.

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

The shared workspace's private GitHub Actions workflow retains its manual/owner-confirmed execution rules. A dedicated native-host validation workflow also runs on the native-host integration branch and matching pull requests, with Node.js 26.14.0 and Rust 1.100.1 on GitHub-hosted Ubuntu. Linux CI does not prove physical microphone capture, macOS/Windows builds or cross-platform acceptance.

**Verification status — 19 December 2026:** the latest complete exact-head code run was commit `a75fd6aeef724100d7deaf5b9d73892964fe6daf`, GitHub Actions [run #50390960147](https://github.com/conz20/Brightdesk-Voice/actions/runs/50390960147). Node.js 26.14.0 passed all 155 checks/tests; Rust/Cargo 1.100.1 passed formatting, all shared workspace test suites and nine native-host tests; Clippy passed with warnings denied; the Linux release executable built offline. The generated native-host lockfile, dependency metadata/tree and executable checksum were retained in CI artifact [17269160206](https://github.com/conz20/Brightdesk-Voice/actions/runs/50390960147). Subsequent edits to TypeScript declarations and documentation are being rechecked separately. The native-host lockfile is not yet committed, source-level third-party licence/security review remains open, and physical microphone, macOS/Windows packaging, model inference, measured language quality and all ten product adapters are not verified. No customer-ready dictation feature is claimed.

## Contributing and shared-product integration

Brightdesk-Voice is the single shared engineering home for dictation and voice-input capabilities used by the ten Brightdesk products. New shared capture, recognition, language, accessibility, privacy, security, testing and documentation work belongs here first; product-specific controls and text insertion remain in the owning product repositories.

### Contribution areas

- **Audio capture:** microphone discovery and selection, platform permissions, bounded capture, format conversion, resampling, device loss and safe shutdown.
- **Speech recognition:** provider-neutral local recognition, model admission, partial/final transcripts, cancellation and resource limits.
- **Language support:** language and locale selection, script preservation, dialect evaluation, confidence handling and evidence-based support status.
- **Dictation experience:** punctuation and formatting commands, correction workflows, hands-free controls and accessible status/error messaging. These remain planned until implemented and tested.
- **Product integration:** one stable shared API and thin adapters for Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace.
- **Trust and delivery:** offline operation, model/dependency provenance, licence and security review, reproducible builds, platform acceptance and documentation.

### Active integration work — 19 December 2026

The CPAL capture/session work, trusted Electron bridge and JSON-lines native-host prototype are being reviewed as a stacked integration series. The newest native-host draft is [PR #61](https://github.com/conz20/Brightdesk-Voice/pull/61); it depends on its bridge-base branch, and the stack is not merged to `main` yet:

- [PR #61 — Rust native-host protocol and CPAL device discovery](https://github.com/conz20/Brightdesk-Voice/pull/61): adds the bounded Rust JSON-lines executable, CPAL input-device listing, Node/Electron adapter, preload API, and product insertion-lease contract. Its exact-head Linux run passed 155 Node checks/tests, shared/native Rust tests, Clippy and the offline release build. Start still returns `model-unavailable`; no microphone capture, production ASR model or product adapter is implemented.
- [PR #55 — current-main CPAL 0.18.2 integration](https://github.com/conz20/Brightdesk-Voice/pull/55): carries the CPAL source, exact Cargo-generated lockfile and callback-safety changes from the tested PR #42 onto the current baseline. The current-main port preserves MIT package metadata and the approved Node.js 26.14.0 / Rust 1.100.1 toolchain; the stack is covered by PR #61's exact-head Linux run, but PR #55 itself remains a separate draft branch.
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

The shared audio and recognition contracts, bounded worker/session foundations, language research inventories, model-pack validators, a V1 Electron bridge package, local process client, editor insertion lease and Rust CPAL device-enumeration host prototype are present across the draft integration stack. The current Electron/native adapter, owner-navigation cancellation and public package exports passed exact-head Linux CI; hardware acceptance, non-Linux builds and the offline ASR/model gate remain open. The native process refuses Start until a production local recognizer/model is approved. Real microphone capture, verified recognition languages, all ten product adapters, Windows/macOS acceptance, locked dependency admission and customer packaging are **not yet complete**.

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
- [Trusted Electron V1 bridge package](packages/bridge-contract/README.md)
- [Ten-product package consumption guide](docs/BRIGHTDESK-VOICE-PACKAGE-INTEGRATION.md)
- [Native-host JSON-lines protocol](docs/NATIVE-HOST-JSONL-PROTOCOL.md)
- [Native-host CI verification and dependency evidence](docs/NATIVE-HOST-CI-VERIFICATION.md)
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

Brightdesk-Voice is active engineering infrastructure. The backend-neutral audio and recognition foundations, language research data, model-resource validators and a Linux-verified shared Electron/native-host adapter are in the repository. Production microphone-to-transcript recognition, all ten product integrations, physical platform acceptance and customer packaging are not yet complete.

Do not describe dictation as working or customer-ready until those checks and integrations have passed.
