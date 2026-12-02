# Brightdesk-Voice

**Role:** shared local voice and dictation infrastructure for Brightdesk  
**Status:** active engineering; implementation and verification in progress  
**Release:** not approved for customer use  
**Updated:** 2 December 2026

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

The repository contains two Rust workspace crates and an initial Electron locale bridge:

- `adapters/electron/system-language-preferences.mjs` reads Electron's ordered preferred-system-language list in the main process after `app.whenReady()`; it does not inspect user content or use the network.
- `brightdesk-voice-core::language_preferences` validates those tags and safely matches them to exact or compatible local model languages. This is a first integration layer, not a completed installer or product integration.

- `brightdesk-voice-audio` — bounded audio storage, PCM conversion/downmixing, a preallocated single-producer/single-consumer (SPSC) hand-off ring, streaming resampling, backend-neutral device and capture contracts, recognition-worker plumbing, coordinated dictation-session lifecycle, and speaking-rate measurement for the guided English acceptance procedure.
- `brightdesk-voice-core` — the provider-neutral local-recognition contract, including language tags, model capability checks, request and PCM validation, partial/final transcript segments, session completion and cancellation, and typed errors.
- `brightdesk-voice-core::language_preferences` — ordered system-language validation and conservative language/locale matching.
- `brightdesk-voice-core::model_pack_selection` — metadata-only selection of one uniquely matching, already-approved pack version by reviewed BCP 47 language, recognition mode, platform, storage and RAM budget. It refuses ambiguous model choices and does not install or download resources.

The audio pipeline is structured so that microphone callbacks perform bounded hand-off work while resampling and recognition work happen outside the callback. The SPSC ring is a preallocated atomic hand-off primitive. The separate `BoundedSampleBuffer` uses a non-blocking mutex; it is not lock-free and has not been approved as a real-time callback implementation.

The backend-neutral capture layer defines device discovery, supported input-configuration selection, explicit start/stop/cancel behavior, callback-state checks, error handling and capture-health diagnostics. Fake-backend tests exercise lifecycle and failure cases without opening real hardware.

The recognition worker connects queued PCM to the provider-neutral recognizer session and handles resampling, bounded scratch storage, finish and cancellation. The coordinated dictation session owns the capture and worker lifecycles together.

**These components are engineering foundations, not a working microphone-to-transcript feature yet.** The current tests use fake capture backends and test recognizers, including a no-op recognizer and scripted transcript fixtures. They do not demonstrate real speech recognition.

## What is not implemented or verified yet

The following work remains outstanding:

- A real CPAL microphone/device adapter and physical microphone capture.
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

## Language coverage and research data

Brightdesk-Voice is intended to support a broad range of spoken languages, locales, scripts and regional variants. Coverage is an active research and evaluation programme, not a current support claim.

The repository keeps three kinds of data separate:

- **Recognition catalogue:** `data/language-coverage.json` contains 363 distinct BCP 47 language-tag entries. 101 have upstream model-language claims and 262 are awaiting model evaluation. Model claims are not verified Brightdesk support.
- **Speech-corpus inventory:** `data/speech-corpus-inventory.json` records metadata for 340 distinct Common Voice locale identifiers across Scripted Speech v27.0 (295 locales) and Spontaneous Speech v5.0 (80 locales); 35 locale identifiers occur in both. The repository contains inventory metadata only, not recordings or transcripts.
- **Glottolog discovery data:** `data/glottolog-languoid-inventory.json` records the full 27,275-row Glottolog 5.4 languoid snapshot. The separate `data/global-language-inventory.json` is a focused projection containing 7,685 source-classified Spoken L1 Language records and 228 Sign Language records. These figures overlap and must not be added together. They are not an exhaustive world census or a recognition-support list.

Sign languages are a separate modality and are not microphone dictation. Missing identifiers are not invented, and no BCP 47 tag or recognition capability is inferred solely from a Glottolog record.

The catalogue, schemas, attribution, source-refresh scripts and validation tests are maintained in the repository. Inventory refreshes are explicit repository-maintenance tasks. Customer software must not download corpus media or fetch language catalogues from third parties at runtime.

See [Language coverage](docs/LANGUAGE-COVERAGE.md), [Global language inventory methodology](docs/GLOBAL-LANGUAGE-INVENTORY.md), and [Third-party notices](THIRD_PARTY_NOTICES.md). First-install locale detection and shared language-pack setup are specified in [First-install language detection](docs/FIRST-INSTALL-LANGUAGE-DETECTION.md). The additional pinned [Omnilingual ASR language/script claim inventory](data/omnilingual-asr-language-claims.json) is research metadata only, not a verified support list.

## Runtime and model candidates

The following are engineering candidates, not integrated dependencies or approved customer resources:

- **CPAL 0.18.2** — the reviewed direction for cross-platform microphone and audio-device access. The CPAL crate is not currently in the Cargo workspace; the platform adapter, exact resolved dependency set, full licence/security review, offline build and hardware tests remain outstanding.
- **Sherpa-ONNX 2.0.1** — the reviewed direction for a local Rust speech-recognition runtime. The Sherpa Rust crate, native libraries and model weights are not currently integrated into this workspace or committed to this repository.

Whisper `tiny.en`, multilingual Whisper, Qwen3-ASR and streaming model families are research candidates. Their language claims, model rights, conversion provenance, resource requirements, measured quality and offline delivery must be reviewed independently. The English-only `tiny.en` candidate is not a multilingual solution. A runtime's licence does not automatically grant rights to model weights or training data.

The [Sherpa candidate audit](docs/SHERPA-ONNX-2.0.1-CANDIDATE-AUDIT.md), [Rust integration design](docs/SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md) and [model evaluation](docs/ASR-MODEL-CANDIDATE-EVALUATION.md) record the current research and outstanding admission gates.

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

- Rust toolchain: **1.99.1** (workspace minimum Rust version: 1.88).
- Node.js: **24.22.2**.

Run the checks with those exact toolchains:

```bash
npm run check
cargo fmt --all -- --check
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

The private GitHub Actions workflow runs on the approved self-hosted macOS ARM64 runner, uses read-only repository permissions and pinned actions, and checks the Node.js validators/tests plus Rust formatting, tests and Clippy.

**Verification status — reviewed 2 December 2026:** the latest recorded main-branch workflow [run 43425315756](https://github.com/conz20/Brightdesk-Voice/actions/runs/43425315756) and preceding run [43424477877](https://github.com/conz20/Brightdesk-Voice/actions/runs/43424477877) were both cancelled before any workflow steps ran. No logs or executed steps were available. These cancellations are not successful verification, but they are not evidence of a source-code test failure either. The current `main` source contains **201 written Rust tests** (163 audio-crate tests and 38 core-contract tests); they have not yet been compiled or executed successfully. Formatting, compilation, tests and Clippy still require a successful exact-head run on the approved private runner. The CPAL microphone adapter, physical microphone stream, real-model inference, language accuracy and cross-platform hardware acceptance are not verified. Draft [PR #30](https://github.com/conz20/Brightdesk-Voice/pull/30) proposes a CPAL capture adapter and is not part of `main`.

## Repository guide

- [Architecture](ARCHITECTURE.md)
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
