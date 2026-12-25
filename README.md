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

- `brightdesk-voice-audio` — bounded audio storage, PCM conversion/downmixing, a preallocated single-producer/single-consumer (SPSC) hand-off ring, streaming resampling, backend-neutral device and capture contracts, recognition-worker plumbing, coordinated dictation-session lifecycle, and speaking-rate measurement for the guided English acceptance procedure. The stacked integration branch adds a CPAL 0.18.2 device adapter and links the session lifecycle to one Dictation-button activation. The latest exact-head Linux workflow passed the shared and native-host test suites, Clippy and release build; real hardware and non-Linux acceptance remain open.
- `brightdesk-voice-core` — the provider-neutral local-recognition contract, including language tags, model capability checks, request and PCM validation, partial/final transcript segments, session completion and cancellation, and typed errors.

The audio pipeline is structured so that microphone callbacks perform bounded hand-off work while resampling and recognition work happen outside the callback. The SPSC ring is a preallocated atomic hand-off primitive. The separate `BoundedSampleBuffer` uses a non-blocking mutex; it is not lock-free and has not been approved as a real-time callback implementation.

The backend-neutral capture layer defines device discovery, supported input-configuration selection, explicit start/stop/cancel behavior, callback-state checks, error handling and capture-health diagnostics. Fake-backend tests exercise lifecycle and failure cases without opening real hardware.

The recognition worker connects queued PCM to the provider-neutral recognizer session and handles resampling, bounded scratch storage, finish and cancellation. The coordinated dictation session owns the capture and worker lifecycles together. It also owns Off/Starting/Listening/Stopping state and provides one `activate_button()` operation for start and stop. The fixed-channel Electron main/preload bridge, bounded local native-process client, product-owned insertion lease and Rust JSON-lines host with CPAL input-device enumeration are now merged to `main` as shared infrastructure. Exact-head Linux CI passed in [run #50393623428](https://github.com/conz20/Brightdesk-Voice/actions/runs/50393623428). The host now runs dictation with the installed Moonshine model; see [Offline dictation](#offline-dictation--implementation-and-release-status).

**These components are engineering foundations, not a working microphone-to-transcript feature yet.** The current tests use fake capture backends and test recognizers, including a no-op recognizer and scripted transcript fixtures. They do not demonstrate real speech recognition.

## What is not implemented or verified yet

The following work remains outstanding:

- Physical microphone permission, real-device capture and shutdown acceptance on Windows, macOS and Linux. Linux CPAL device-enumeration code is compiled and tested in CI; real hardware interaction is not.
- A production local speech-recognition adapter and approved model weights.
- Measured recognition quality, latency, CPU/memory use and language-by-language acceptance results.
- Product adapters and user-interface integration in the ten Brightdesk products.
- Complete native dependency, licence, security, offline-build, installer and cross-platform release verification.

Do not treat a backend-neutral capture contract, a test recognizer, a language inventory entry or a candidate model as proof that dictation works.

## Local voice conversion — implementation and release status

Brightdesk Voice now has a separate audio-to-audio RVC conversion subsystem. It is kept independent from the speech-to-text recognizer and transcript event stream. The previous unlicensed Storytold prototype remains excluded.

[PR #68](https://github.com/conz20/Brightdesk-Voice/pull/68) added the following, now in `main`:

- A separate V1 conversion contract and trusted Electron main/preload IPC boundary.
- An opt-in `rvc-cpu` native runtime pinned to `MosRat/vocal-fast-rs` v0.4.1 at `5ffc3637f27af1cf74f57394a81a1096106adc48`, with upstream default/model-import network features disabled.
- A native duplex microphone-to-speaker processing session with bounded worker buffers; it does not pass PCM audio or file paths through renderer IPC.
- A content-derived SHA-256 local model catalogue. Replacing or removing a model invalidates its previous approval.
- A sandboxed local manager that lists local models and audio devices, requires explicit confirmation of model licence rights and source-voice permission, and supports revoking approval.
- A shared installer helper that builds pinned oneDNN 3.14.2 in THREADPOOL mode, builds the native host, stages the matching dynamic library and legal notices, and writes a SHA-256 runtime manifest.

Brightdesk Suite and all ten products use the shared manager in their `main` branches; Lists joined with [#61](https://github.com/conz20/Brightdesk-Lists/pull/61). Installers place the native host and its oneDNN runtime under `resources/native-host`. No voice model weights are bundled or downloaded.

**Verified automatically:** the engine and the merged product installers build on Windows x64, macOS universal and Linux x64, and the adapter is tested against the compiled engine on each. Tests also load a synthetic model made of random numbers and convert a tone with the real engine. On Linux, a full Start and Stop session runs through virtual audio devices (`scripts/check-virtual-audio.sh`). The installed-product check installs the Suite and all ten products, built from `main`, on Windows and Linux, and the ten products on an Apple Silicon Mac and an Intel Mac (the Suite's macOS download is too large for a hosted Mac), opens Voice, approves the synthetic model and uninstalls; on Linux it also runs Start and Stop. These tests show that the engine runs, not how a voice sounds. **Not yet verified:** converting a real voice with a licensed model, physical microphones and speakers, and signed macOS builds. Do not describe voice conversion as ready for release until that evidence exists.

See the [voice-conversion adoption and installer plan](docs/VOICE-CONVERSION-ADOPTION.md), [third-party notices](THIRD_PARTY_NOTICES.md), and [native-host CI workflow](.github/workflows/native-host-validation.yml).

## Native process and Electron bridge prototype

The shared `@brightdesk/voice` package now contains fixed V1 IPC channel names, a narrow `contextBridge` API, a trusted main-process session owner, a bounded JSON-lines child-process adapter and a product-owned transcript insertion lease. The native Rust executable can enumerate input devices through CPAL and returns bounded device metadata.

The native process runs dictation when the product passes its installed dictation folder; without that folder, Start still returns `model-unavailable` and the microphone stays closed. See [Offline dictation](#offline-dictation--implementation-and-release-status) for what is built and tested. Keep product buttons hidden until `getCapabilities` reports `dictation: true` and the product's insertion adapter passes its own end-to-end tests.

## Offline dictation — implementation and release status

Dictation turns speech into text on the device with the Moonshine Voice v0.1.6 Tiny English streaming model. Nothing is sent anywhere, and nothing is downloaded by the installed product.

- **Packaging.** `prepareNativeHost` stages the runtime and model in `dictation/` beside the host, at build time only. Every file comes from the official Moonshine locations pinned in [the asset manifest](data/moonshine-voice-v0.1.6-assets.json) and is kept only if its size and SHA-256 match ([`scripts/prepare-dictation-pack.cjs`](scripts/prepare-dictation-pack.cjs)).
- **Loading.** The product passes that folder to the host as `dictationDirectory`. Before the microphone opens, the host checks every model file against the same pinned size and SHA-256, and loads the runtime library from that folder only. A missing folder reports `model-unavailable`; an altered file reports `model-invalid`.
- **Sessions.** Start opens the chosen microphone and sends partial and final transcript events. Stop sends the remaining final text, then `stopped`; Cancel discards it. A lost microphone ends the session with one `failed` event. Dictation and voice conversion never run at the same time. English is the only language this model offers.
- **Checks.** Rust tests drive a whole session through a scripted recogniser without a microphone. The [speech check](.github/workflows/dictation-speech-check.yml) speaks a synthetic sentence into a virtual microphone on Linux and checks that the packaged host writes it down.

| Platform | Dictation in the build |
| --- | --- |
| Linux x64 | Packaged; checked in CI with synthetic speech through a virtual microphone, and through the model directly |
| macOS on Apple Silicon | Packaged; the runtime library is linked at build time from Moonshine's official static library. Checked in CI with speech from the system voice |
| Windows x64 | Packaged; linked the same way, and ships Microsoft's C++ runtime files beside it. Checked in CI with speech from the system voice |
| macOS on Intel, Windows ARM64, Linux ARM64 | Not available: Moonshine v0.1.6 has no build for them. `getCapabilities` reports `dictation: false` |

Not yet done: the ten products' Dictation buttons and text insertion, and a person speaking into a physical microphone.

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
- **Moonshine Voice v0.1.6** — the preferred *streaming* candidate for the native recognizer adapter, but not admitted. Its streaming models are MIT-licensed; the C API supports incremental transcripts. Native runtime binaries, their third-party dependencies and model packs still need provenance, licence, security and platform review. The release has no prebuilt Intel macOS or Windows ARM64 archive. Australian-English quality is unverified. See the [v0.1.6 candidate review](docs/MOONSHINE-VOICE-STREAMING-V0.1.6-CANDIDATE-REVIEW.md).
- **Sherpa-ONNX 2.0.4** — an alternative Rust ASR runtime candidate, not selected or admitted. Its build script may download native archives unless a verified local archive/library directory is supplied. The complete native/dependency licence and security review, offline build, target packaging and model rights remain open. See the [v2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md).

Whisper `tiny.en`, multilingual Whisper and Qwen3-ASR remain alternative research candidates. Their language claims, model rights, conversion provenance, resource requirements, measured quality and offline delivery must be reviewed independently. A runtime's licence does not automatically grant rights to model weights or training data.

The [Moonshine Voice v0.1.6 streaming candidate review](docs/MOONSHINE-VOICE-STREAMING-V0.1.6-CANDIDATE-REVIEW.md), [Sherpa-ONNX 2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md), [historical Sherpa 2.0.1 integration sketch](docs/SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md), and [model evaluation](docs/ASR-MODEL-CANDIDATE-EVALUATION.md) record runtime, model and admission evidence. The [cross-platform dictation design](docs/CROSS-PLATFORM-DICTATION-DESIGN.md) records the shared implementation and platform acceptance plan.

## Model-pack safety and native archives

Optional local model packs have a versioned manifest contract, schema and example in:

- [Model-pack manifest policy](docs/MODEL-PACK-MANIFEST.md)
- [Example metadata](data/model-pack.example.json)
- [Manifest schema](schemas/model-pack-manifest.schema.json)
- [Moonshine Voice 0.1.6 streaming candidate metadata](data/moonshine-streaming-model-pack.example.json)
- [Moonshine streaming manifest schema](schemas/moonshine-streaming-model-pack.schema.json)
- [Trusted Ed25519 keyring schema](schemas/model-pack-trusted-keyring.schema.json)
- [Model-pack validator](scripts/validate-model-pack.mjs)

The validator supports explicit schema selection with `--schema`. The legacy `validate:model-packs` command checks the historical Sherpa example; `validate:moonshine-model-packs` checks a metadata-only Moonshine Voice streaming candidate. The Moonshine sample contains no model files and is not approved for capture or local redistribution.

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

The shared workspace's private GitHub Actions workflow retains its manual/owner-confirmed execution rules. A dedicated native-host validation workflow runs on the native-host branch and matching pull requests, using Node.js 26.14.0 and Rust 1.100.1 on GitHub-hosted Ubuntu. Linux CI does not prove physical microphone capture, macOS/Windows builds or cross-platform acceptance.

**Verification status — 19 December 2026:** the merged shared Voice stack passed exact-head checks in [GitHub Actions run #50393623428](https://github.com/conz20/Brightdesk-Voice/actions/runs/50393623428): 158 Node checks/tests, 255 shared Rust tests, nine native-host tests, both formatting checks, Clippy with warnings denied, and the offline Linux release build. The generated native-host Cargo.lock, dependency metadata/tree and executable checksum are retained in CI artifact [17269058041](https://github.com/conz20/Brightdesk-Voice/actions/runs/50393623428); the lockfile is generated per run rather than committed. Still outstanding are source-level native dependency/licence review, microphone capture, an admitted offline recognizer/model, macOS/Windows builds and packaging, measured language quality, and all ten product integrations. No customer-ready dictation feature is claimed.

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

The shared V1 Electron/native adapter and CPAL input-device host have been merged to `main` in [PR #61](https://github.com/conz20/Brightdesk-Voice/pull/61). The merge provides:
- A CommonJS/ESM `@brightdesk/voice` package with fixed versioned IPC channels, strict main-frame and WebContents ownership checks, navigation/destruction cancellation, typed event validation and a product-owned transcript insertion lease.
- A bounded JSON-lines native-process client and Rust host that enumerates microphone devices through CPAL.
- A single-button Rust session state foundation and literal-first spoken-command proposal parser.
- Exact-head Linux CI evidence on the merged code.

The native host intentionally remains fail-closed: it returns `model-unavailable` for Start and does not open a microphone or emit speech. The next shared-engine gate is to integrate an admitted streaming ASR runtime/model, keep inference local, and connect capture/recognition to the V1 partial/final event lifecycle.

The current ASR investigation is recorded in [Moonshine Voice v0.1.6 candidate review](docs/MOONSHINE-VOICE-STREAMING-V0.1.6-CANDIDATE-REVIEW.md). This is a candidate only; no upstream code, native archive or model weights are included or approved yet.

Audio-to-audio conversion is a separate, opt-in `rvc-cpu` feature of the native host. See [Local voice conversion](#local-voice-conversion--implementation-and-release-status) for its status. Dictation is described in [Offline dictation](#offline-dictation--implementation-and-release-status).

The ten product repositories still need main/preload wiring and stable editor-target insertion adapters. Pages and Sheets already have separate legacy capture paths; those must be replaced only when the native capture and recognizer path passes end-to-end acceptance. Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace need their own insertion-target tests. No product should enable the microphone UI before its own acceptance checks pass.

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
- [Voice adapter guide](docs/VOICE-ADAPTER.md)
- [Local voice-conversion adoption and integration plan](docs/VOICE-CONVERSION-ADOPTION.md)
- [Cross-platform dictation design and acceptance](docs/CROSS-PLATFORM-DICTATION-DESIGN.md)
- [Shared product-facing dictation API](docs/DICTATION-PRODUCT-API.md)
- [Trusted Electron V1 bridge package](packages/bridge-contract/README.md)
- [Ten-product package consumption guide](docs/BRIGHTDESK-VOICE-PACKAGE-INTEGRATION.md)
- [Native-host JSON-lines protocol](docs/NATIVE-HOST-JSONL-PROTOCOL.md)
- [Native-host CI verification and dependency evidence](docs/NATIVE-HOST-CI-VERIFICATION.md)
- [V1 bridge contract validator](packages/bridge-contract/README.md)
- [Sherpa-ONNX 2.0.4 candidate audit](docs/SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md)
- [Moonshine Voice v0.1.6 streaming candidate review](docs/MOONSHINE-VOICE-STREAMING-V0.1.6-CANDIDATE-REVIEW.md)
- [Historical Moonshine Tiny English model candidate review](docs/MOONSHINE-TINY-EN-MODEL-CANDIDATE-REVIEW.md)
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

## Project #4 activity notifications

This repository's GitHub Actions workflow can send a minimal activity notification to the Brightdesk Project #4 monitor in `Brightdesk-Assets`. It covers approved repository activity events, including issues, pull requests, reviews, checks, releases and completed workflows. The sender runs on GitHub-hosted runners with read-only `GITHUB_TOKEN` permissions and uses the separate `BRIGHTDESK_PROJECT4_DISPATCH_TOKEN` secret only to notify `Brightdesk-Assets`. Payloads contain the approved repository name and activity category, not issue or pull-request text, commit messages, file paths, check output, artifacts or customer content.

This is maintainer-only automation, not a customer-facing feature or runtime dependency. Delivery remains inactive until the owner configures the dispatch secret and verifies an end-to-end event.
