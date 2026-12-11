# Roadmap

This roadmap records the owner-approved direction: Brightdesk-Voice will become the shared local dictation engine for the ten approved Brightdesk products. It is not an eleventh product. A checked box requires evidence; a written plan is not implementation.

## Phase 0 — Repository foundation

- [x] Private repository exists.
- [x] Scope, privacy boundaries, architecture, and provenance rules recorded.
- [x] Initial engineering foundation merged into main.
- [x] Owner authorised the dependencies, native components, documentation changes, and main-branch updates required for dictation.
- [ ] Run the manual `ubuntu-latest` workflow only after confirming included GitHub Actions compute is available; the confirmation defaults to false. Do not enable paid overages, use a self-hosted runner, or rely on a developer's laptop.

## Phase 1 — Audio device I/O

- [ ] Review and integrate the current-main-based CPAL adapter/callback-safety port in [draft PR #42](https://github.com/conz20/Brightdesk-Voice/pull/42), with [source PR #30](https://github.com/conz20/Brightdesk-Voice/pull/30) preserved as history. Track remaining work in [issue #41](https://github.com/conz20/Brightdesk-Voice/issues/41); generate the exact Cargo.lock with Rust 1.100.1 and complete dependency/licence review.
- [ ] Build device enumeration and input-device selection.
- [ ] Implement microphone capture for supported sample formats using bounded, preallocated buffers.
- [ ] Add channel conversion and resampling where required.
- [ ] Handle permissions, no-device, device-busy, stream errors, device removal, default-device changes, and reconnection.
- [ ] Implement stop, cancel, and idempotent shutdown.
- [ ] Test callback behavior, buffer bounds, overflow/underflow, contention, and lifecycle.
- [ ] Record Windows, macOS, and Linux hardware evidence separately.

## Phase 2 — Local speech-to-text

- [x] Record the v2.0.4 Rust source/API, build-script network behavior, and official native release-asset metadata; dependency admission remains outstanding.
- [x] Define the v2.0.4 Rust provider integration against the current Brightdesk core contract in [the version-specific integration design](SHERPA-ONNX-2.0.4-RUST-ASR-INTEGRATION-DESIGN.md); this remains design only, not a runtime implementation.
- [ ] Admit and pin an approved Sherpa-ONNX Rust wrapper/sys pair (v2.0.4 is the current candidate; see [the audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md)) and record all resolved Rust and native runtime dependencies.
- [x] Add a separate twelve-record static/shared v2.0.4 archive metadata manifest and version-specific verifier with 20 regression tests, including exact target/linkage filename enforcement; the digest provenance remains upstream-release metadata only and no archive has been independently downloaded or hashed. See [the verification guide](SHERPA-ONNX-2.0.4-NATIVE-ARCHIVE-VERIFICATION.md).
- [ ] Acquire each required archive through controlled intake, independently hash the bytes, inventory native contents/notices and complete licence/security review.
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
- [ ] Evaluate Qwen3-ASR 0.6B and 1.7B (30 languages plus 22 Chinese dialect/variety labels; Apache-2.0 declared) and record exact hardware, runtime and language quality.
- [ ] Evaluate wider-coverage candidates such as Meta MMS (1,107 ASR languages claimed but CC-BY-NC-4.0; blocked pending rights review) and Nemotron 3.5 streaming ASR (40 locale claims with different readiness levels; rights review open).
- [ ] Evaluate multilingual Whisper checkpoints alongside the English-only baseline; keep the model-card figure of 98 training languages separate from the 100 tokenizer language codes.
- [ ] Use the Common Voice v27 scripted (295 locales) and v5 spontaneous (80 locales) inventories to prioritise evaluation gaps, without treating corpus presence as ASR support.
- [ ] Add user language selection, optional confidence-aware language detection, and a way to lock/correct the language.
- [ ] Connect the existing Automatic/LanguageDetection core contract to an admitted production local recognizer with measured language-identification confidence; see [issue #48](https://github.com/conz20/Brightdesk-Voice/issues/48).
- [ ] Offer verified language-pack choices during first-install/first-run, with explicit customer consent, official Brightdesk delivery, skip/add-later behavior and shared resource reuse.
- [ ] Add independent Settings → Dictation → Language preferences and pack management to each of the ten products; per-product preferences remain separate while model files are shared once.
- [ ] Verify every advertised language/locale, including Australian English (en-AU), for the exact model, recognition mode and platform before marking it supported.
- [x] Establish an in-progress 363-entry BCP 47 research inventory, with 340 Common Voice locale identifiers, separate model-claim vs untested statuses, CLDR display-name coverage where available, and explicit IANA/macrolanguage distinctions.
- [x] Add a separate, source-attributed Glottolog 5.4 discovery index (7,685 spoken L1 category records and 228 sign-language category records); do not infer BCP 47 tags or ASR support from discovery records.
- [ ] Expand the inventory beyond current ASR tokenizer and Common Voice locale sources toward a reviewed, fuller inventory of living spoken languages, regional variants, scripts, and platform/mode support using BCP 47/IANA, CLDR, native names, and community review.
- [ ] Keep the JSON Schema validator and regression tests passing in Node.js 26.15.0 CI.
- [ ] Keep source-data licensing visible: do not redistribute raw SIL ISO 639-3 code tables; use standards-compliant identifiers and licensed locale data.
- [ ] Preserve native scripts, right-to-left text, diacritics, combining marks, and locale-specific text formatting.
- [ ] Evaluate code-switching without silent translation or transliteration.
- [x] Define safe spoken-command and formatting behavior in [VOICE-COMMANDS-DESIGN.md](VOICE-COMMANDS-DESIGN.md); this is a design milestone only, not implementation.
- [ ] Implement the explicit opt-in command mode, locale-aware punctuation, safe editing allowlist, and literal-text fallback; tracked in [issue #43](https://github.com/conz20/Brightdesk-Voice/issues/43).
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

- [x] Define and document the shared product-facing API in [the version-1 product dictation contract](DICTATION-PRODUCT-API.md).
- [ ] Implement shared TypeScript command/event types and runtime payload validation.
- [ ] Implement the trusted host/preload/native bridge with sender validation and session ownership.
- [ ] Prove one reference product adapter, including stable insertion targets, partial/final replacement, cancellation, undo/redo, and accessibility.
- [x] Review Brightdesk Pages as the first integration candidate: its existing microphone-permission path is default-deny and user-armed, and its speech-engine research is documented; this is security/research groundwork only, not dictation implementation.
- [ ] Inspect the Pages editor and implement its product-owned microphone/session bridge and stable insertion lease before wiring the shared Voice events.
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

- The independent language-selection work from source [PR #37](https://github.com/conz20/Brightdesk-Voice/pull/37) and model-pack security work from source [PR #28](https://github.com/conz20/Brightdesk-Voice/pull/28) are consolidated in draft [PR #40](https://github.com/conz20/Brightdesk-Voice/pull/40). The CPAL microphone adapter and callback-safety improvements from source [PR #30](https://github.com/conz20/Brightdesk-Voice/pull/30) are carried onto current `main` in separate draft [PR #42](https://github.com/conz20/Brightdesk-Voice/pull/42). Keep the original source PRs open for history and do not merge them independently from their port PRs. Both integration drafts lack exact-head test evidence; PR #42 also lacks the Cargo-generated CPAL lockfile. Track the CPAL lockfile/dependency/hardware gates in [issue #41](https://github.com/conz20/Brightdesk-Voice/issues/41).
- Draft PR #42 contains the CPAL 0.18.3 adapter plus callback-safety changes from PR #30: combined atomic diagnostics, a callback-ingest lease, callback-drain waits during stop/cancel/drop, and fatal malformed-input reporting. Current `main` does not yet contain the adapter or those safeguards. The port must be reviewed and tested before integration via [issue #41](https://github.com/conz20/Brightdesk-Voice/issues/41). Its Cargo.lock resolution, full dependency/licence review, compile, tests and real microphone acceptance remain outstanding. No physical microphone capture is verified.
- The candidate integration branch includes PR #37's first-install system-language preference handling and 1,672-entry source-specific language candidate inventory. The 363-entry recognition catalogue still has zero verified and zero usable-with-limitations languages; no automatic model selection or language-support claim is permitted until independently verified.
- PR #28 adds Unicode-safe portable model-pack path checks and safe-integer validation. Its tests and the combined branch still require exact-head CI.
- The pinned repository toolchains are Node.js 26.15.0 LTS and Rust 1.100.1 stable. The repository workflow uses standard GitHub-hosted `ubuntu-latest`, is manual-only, and requires an explicit confirmation that included compute is available. The current candidate contains 232 written Rust tests, of which 31 are new; no exact-head test result is established.
- The version-1 product API is specified, but the trusted Electron host/preload bridge, native binding, runtime payload validation and all ten product adapters remain unimplemented.
- A production local recognizer and legally admitted model resources remain outstanding. Sherpa-ONNX 2.0.4 is a candidate only; no model pack or native archive is approved for customer redistribution.
- User-facing punctuation/formatting commands, correction behavior and command-versus-dictation disambiguation are not implemented yet; the first implementation slice is tracked in [issue #43](https://github.com/conz20/Brightdesk-Voice/issues/43).
- Complete offline builds, model provenance/rights, language-quality evaluation, performance/security/accessibility review, packaging and Windows/macOS/Linux hardware acceptance remain required.

## Release status

Brightdesk-Voice is an active engineering component. Dictation is the approved product capability, but implementation, CI, model rights, packaging, and platform acceptance remain incomplete. Do not describe dictation as working or customer-ready until the relevant checks pass.
