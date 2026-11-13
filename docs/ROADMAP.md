# Roadmap

This roadmap records the owner-approved direction: Brightdesk-Voice will become the shared local dictation engine for the ten approved Brightdesk products. It is not an eleventh product. A checked box requires evidence; a written plan is not implementation.

## Phase 0 — Repository foundation

- [x] Private repository exists.
- [x] Scope, privacy boundaries, architecture, and provenance rules recorded.
- [x] Initial engineering foundation merged into main.
- [x] Owner authorised the dependencies, native components, documentation changes, and main-branch updates required for dictation.
- [ ] Restore allocation of the approved private self-hosted macOS ARM64 runner and complete a passing CI run.

## Phase 1 — Audio device I/O

- [ ] Verify the mutex-backed bounded buffer (31 tests written) and the separate mutex-free SPSC callback-to-worker ring (12 tests written: ten integration tests plus sequence-counter-wrap and consumed-slot-clearing regressions) with the pinned toolchain; neither has been compiled or passed yet.
- [ ] Verify direct signed 16-bit PCM conversion and interleaved multi-channel downmix into preallocated mono storage.
- [ ] Verify the provider-neutral device catalogue and fail-closed capability probes (17 catalogue tests and six discovery tests written on draft PR #11; not yet compiled or passed).
- [ ] Verify the streaming resampler, including its eighth-order Butterworth downsampling filter (20 tests written; not yet compiled or passed).
- [ ] Verify the provider-neutral capture-session lifecycle, callback PCM ingestion, error-state mapping, non-fatal Xrun counting, and fatal InvalidInput handling (24 fake-backend integration tests plus one Xrun-counter unit test written; not yet compiled or passed).
- [ ] Verify the capture-to-recognizer worker bridge (seven integration tests (six no-op bridge tests plus native-script transcript passthrough) and seven worker unit tests written; it drains and clears the SPSC ring after capture stops, resamples outside the callback, forwards borrowed mono f32 chunks and transcript segments unchanged, clears scratch buffers, and checks output bounds; not yet compiled or passed).
- [ ] Verify the coordinated `DictationSession` lifecycle (nine fake-backend integration tests written; opens paused, starts only on request, rejects duplicate starts without cancelling an active session, enforces capture-before-recognizer shutdown, clears audio on cancellation/fatal errors, and preserves queued transcripts after capture failure; not yet compiled or passed).
- [ ] Add pinned CPAL 0.18.2 dependency and regenerate the exact resolved Cargo.lock with Rust 1.99.1; review the complete dependency tree before use.
- [ ] Verify the provider-neutral input-config selector (eight tests written; prefers 48 kHz then 44.1 kHz, explicitly chooses F32/I16, and uses the lowest advertised minimum rate as a safe fallback; not yet compiled or passed).
- [ ] Implement the CPAL 0.18.2 device adapter using one enumeration snapshot, fallible capability probes, and the verified F32/I16 input-config selection policy.
- [ ] Build and explicitly start a CPAL input stream. Transfer callback samples through the SPSC producer to one recognition worker.
- [ ] Verify channel conversion and sample-rate conversion (multi-channel downmix and a streaming linear resampler with an eighth-order Butterworth anti-alias low-pass filter for downsampling are implemented on draft PR #11; 20 resampler tests are written but unverified).
- [ ] Handle permissions, no-device, device-busy, stream errors, device removal, default-device changes, and reconnection in real CPAL callbacks.
- [ ] Verify stop, cancel, pause, stream drop and idempotent shutdown with physical devices.
- [ ] Test callback behavior, buffer bounds, overflow/underflow, contention, and lifecycle.
- [ ] Record Windows, macOS, and Linux hardware evidence separately.

## Phase 2 — Local speech-to-text

### Provider-neutral contract milestone (draft PR #7)

- [ ] Verify the `brightdesk-voice-core` contract crate with Rust 1.99.1.
- [ ] Execute the 31 core unit tests and seven feature-gated no-op recognizer integration tests (38 written tests total).
- [ ] Confirm language-tag handling, user-selection precedence, confidence fallback, PCM bounds, Unicode preservation, and session cleanup through passing tests.
- [ ] Keep the interface separate from capture, model loading, and product UI; no actual recognizer is implemented by this milestone.


- [ ] Add pinned Sherpa-ONNX 2.0.1 Rust integration and record all Rust and native runtime dependencies.
- [ ] Verify the native build archives for each supported OS/architecture, including their hashes and legal notices.
- [ ] Define a versioned ASR interface independent of capture and product UI.
- [ ] Prototype utterance-level English dictation using the official MIT-licensed Whisper `tiny.en` checkpoint and Sherpa-ONNX OfflineRecognizer; measure end-of-phrase latency and Australian-English accuracy.
- [ ] Evaluate a separately licensed streaming ASR model for live partial text. Do not use the Zipformer export while original checkpoint rights remain unclear.
- [ ] Confirm model-weight and training-data rights independently from the engine-library licence.
- [ ] Add a controlled model-resource layout with integrity checking and clear missing/corrupt-model errors.
- [ ] Implement partial results, final results, endpointing, cancellation, and recognizer reset.
- [ ] Verify recognition locally with representative speech samples without uploading them.

## Phase 3 — Dictation quality and language resources

- [ ] Add voice activity detection and endpointing that avoid truncating speech or inventing words from silence.
- [ ] Measure recognition latency, real-time factor, CPU/RAM use, and audio dropouts.
- [ ] Implement language/locale metadata and a BCP 47 language registry; do not hard-code English in the engine API.
- [ ] Evaluate multilingual Whisper rather than treating the English-only `tiny.en` baseline as the final recognizer.
- [ ] Evaluate Qwen3-ASR 0.6B (30 languages plus 22 Chinese dialect/variety labels; Apache-2.0 declared; 1.88 GB weights) and record exact hardware, runtime and language quality.
- [ ] Evaluate wider-coverage candidates such as Meta MMS (1,107 ASR languages claimed but CC-BY-NC-4.0; blocked pending rights review) and Nemotron 3.5 streaming ASR (40 locale claims with different readiness levels; rights review open).
- [ ] Evaluate multilingual Whisper checkpoints alongside the English-only baseline.
- [ ] Add user language selection, optional confidence-aware language detection, and a way to lock/correct the language.
- [ ] Expand the machine-readable language/model registry from its starter seed into a reviewed inventory of living spoken languages, dialects, regional variants, scripts, and platform/mode support, using BCP 47/IANA and Unicode CLDR.
- [ ] Keep source-data licensing visible: do not redistribute raw SIL ISO 639-3 code tables; use standards-compliant identifiers and licensed locale data.
- [ ] Preserve native scripts, right-to-left text, diacritics, combining marks, and locale-specific text formatting.
- [ ] Evaluate code-switching without silent translation or transliteration.
- [ ] Add punctuation/capitalisation behavior per language and locale; do not apply English rules globally.
- [ ] Connect approved Brightdesk language resources and dictionary assistance.
- [ ] Prioritise language gaps as well as widely spoken languages, including indigenous, regional, and lower-resource languages.
- [ ] Test names, technical terms, numbers, punctuation, corrections, and mixed-language edge cases with native/fluent speakers.
- [ ] Keep raw audio and dictated content out of logs, telemetry, and persistent storage.

## Phase 4 — Broad language coverage

- [ ] Use one engine API for multiple speech models and language-resource packs.
- [ ] Track every evaluated language, locale, dialect, script, model, platform, and recognition mode in [LANGUAGE-COVERAGE.md](LANGUAGE-COVERAGE.md).
- [ ] Use evidence-based coverage levels: verified, usable with limitations, experimental, or not yet available.
- [ ] Do not permanently exclude a language because it is low-resource or uncommon.
- [ ] Build and evaluate language-specific models where a multilingual model is not accurate enough.
- [ ] Define a separate visual-language research track for sign languages; microphone dictation does not cover signing.

## Phase 5 — Integration with the Brightdesk ecosystem

The owner has authorised integration into the existing ten products. No separate product-creation decision is needed.

- [ ] Define and document the shared product-facing API.
- [ ] Add a product adapter for Pages.
- [ ] Add a product adapter for Sheets.
- [ ] Add a product adapter for Decks.
- [ ] Add a product adapter for Notes.
- [ ] Add a product adapter for Database.
- [ ] Add a product adapter for Forms.
- [ ] Add a product adapter for Lists.
- [ ] Add a product adapter for Planner.
- [ ] Add a product adapter for To Do.
- [ ] Add a product adapter for Workspace.
- [ ] Ensure each product owns its dictation controls, microphone-active indication, permissions messaging, and transcript insertion target.
- [ ] Verify that Voice remains shared infrastructure and is not presented as product eleven.

## Phase 6 — Packaging and release verification

- [ ] Verify Windows, macOS, and Linux builds with the pinned Brightdesk toolchain.
- [ ] Include required native libraries and approved model resources in the appropriate package/resource delivery path.
- [ ] Generate complete third-party legal notices and model-resource notices.
- [ ] Verify SHA-256 manifests and offline install/operation.
- [ ] Test install, upgrade, repair, remove, and preservation of product documents/settings.
- [ ] Verify microphone permission and privacy behavior in packaged builds.
- [ ] Complete performance, security, dependency, and accessibility reviews.
- [ ] Publish no support or release claims until evidence exists for the target platform.

## Current blockers

- Earlier Actions runs failed before job/runner allocation. The latest exact-head PR #11 run [43397180668](https://github.com/conz20/Brightdesk-Voice/actions/runs/43397180668) has one queued job (`131790850518`) with no runner assignment or steps. The owner confirmed that Brightdesk-Voice has zero registered self-hosted runners; the Lists runner is repository-scoped and is not eligible. No checkout, formatting, compilation, test, or Clippy step has run. See [issue #3](https://github.com/conz20/Brightdesk-Voice/issues/3).
- The active PR #11 branch contains 142 written audio tests and 38 written core tests (180 total). None has been compiled or executed successfully.
- This execution environment has no Rust compiler or Cargo and cannot reach the official Rust distribution host, so a local Rust verification could not be performed here.
- No model has been approved for redistribution. Runtime-library permission does not resolve model-weight licensing.
- Language coverage is not yet implemented. The initial `tiny.en` model is English-only; multilingual coverage requires additional approved model/resource packs and verification.

## Release status

Brightdesk-Voice is an active engineering component. Dictation is the approved product capability, but implementation, CI, model rights, packaging, and platform acceptance remain incomplete. Do not describe dictation as working or customer-ready until the relevant checks pass.
