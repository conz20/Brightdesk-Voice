# Roadmap

This roadmap records the owner-approved direction: Brightdesk-Voice will become the shared local dictation engine for the ten approved Brightdesk products. It is not an eleventh product. A checked box requires evidence; a written plan is not implementation.

## Phase 0 — Repository foundation

- [x] Private repository exists.
- [x] Scope, privacy boundaries, architecture, and provenance rules recorded.
- [x] Initial engineering foundation merged into main.
- [x] Owner authorised the dependencies, native components, documentation changes, and main-branch updates required for dictation.
- [ ] Restore working GitHub-hosted runner allocation and complete a passing CI run.

## Phase 1 — Audio device I/O

- [ ] Add pinned CPAL 0.18.2 dependency and record its exact resolved dependency tree.
- [ ] Build device enumeration and input-device selection.
- [ ] Implement microphone capture for supported sample formats using bounded, preallocated buffers.
- [ ] Add channel conversion and resampling where required.
- [ ] Handle permissions, no-device, device-busy, stream errors, device removal, default-device changes, and reconnection.
- [ ] Implement stop, cancel, and idempotent shutdown.
- [ ] Test callback behavior, buffer bounds, overflow/underflow, contention, and lifecycle.
- [ ] Record Windows, macOS, and Linux hardware evidence separately.

## Phase 2 — Local speech-to-text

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
- [ ] Evaluate Qwen3-ASR 0.6B and 1.7B (30 languages plus 22 Chinese dialect/variety labels; Apache-2.0 declared) and record exact hardware, runtime and language quality.
- [ ] Evaluate wider-coverage candidates such as Meta MMS (1,107 ASR languages claimed but CC-BY-NC-4.0; blocked pending rights review) and Nemotron 3.5 streaming ASR (40 locale claims with different readiness levels; rights review open).
- [ ] Evaluate multilingual Whisper checkpoints alongside the English-only baseline; keep the model-card figure of 98 training languages separate from the 100 tokenizer language codes.
- [ ] Use the Common Voice v27 scripted (295 locales) and v5 spontaneous (80 locales) inventories to prioritise evaluation gaps, without treating corpus presence as ASR support.
- [ ] Add user language selection, optional confidence-aware language detection, and a way to lock/correct the language.
- [x] Establish an in-progress 363-entry BCP 47 research inventory, with 340 Common Voice locale identifiers, separate model-claim vs untested statuses, CLDR display-name coverage where available, and explicit IANA/macrolanguage distinctions.
- [x] Add a separate, source-attributed Glottolog 5.4 discovery index (7,685 spoken L1 category records and 228 sign-language category records); do not infer BCP 47 tags or ASR support from discovery records.
- [ ] Expand the inventory beyond current ASR tokenizer and Common Voice locale sources toward a reviewed, fuller inventory of living spoken languages, regional variants, scripts, and platform/mode support using BCP 47/IANA, CLDR, native names, and community review.
- [ ] Keep the JSON Schema validator and regression tests passing in Node.js 26.14.0 LTS CI.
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

- The shared audio pipeline and the related multilingual/model-resource research are now present on `main`. Earlier pull-request references in this roadmap describe the development history, not work waiting to be copied.
- The Rust workspace has written tests for the buffer, core recognition contract, capture/device lifecycle, worker, dictation session, and speaking-rate measurement. They have **not** yet been confirmed by a successful exact-head formatting, compile, test, and Clippy run.
- The private self-hosted macOS ARM64 runner must complete the combined Rust and Node.js checks. Previous runs were blocked before runner assignment; see [runner investigation #3](https://github.com/conz20/Brightdesk-Voice/issues/3). No successful CI result is claimed here.
- The language registry, Glottolog inventories and Omnilingual candidate list are discovery/evaluation resources, not measured recognition support. The 1,672 upstream identifiers have no assigned BCP 47 tags and must not be used directly for automatic first-install selection. Sign-language records are not microphone dictation.
- No real CPAL microphone adapter or production recognizer is yet confirmed in the application. The existing worker tests use test recognizers; no physical microphone or speech-model inference pass is claimed.
- No model pack or Sherpa native archive has been approved for customer redistribution. Complete native dependency/licence/security review, offline builds, model provenance and rights checks, language-quality evaluation, and platform acceptance remain required.
- The Node.js 26.14.0 LTS workflow is configured to validate the language catalogue, model-pack manifests, native-archive verifier, and regression tests. These checks still need a successful run on the approved private runner.

## Release status

Brightdesk-Voice is an active engineering component. Dictation is the approved product capability, but implementation, CI, model rights, packaging, and platform acceptance remain incomplete. Do not describe dictation as working or customer-ready until the relevant checks pass.


## Phase 7 — Omnilingual ASR language-candidate inventory

- [x] Import the pinned upstream language/script identifiers into a separate research inventory without claiming Brightdesk support.
- [x] Preserve the upstream per-language 7B LLM metrics and report missing/extra result rows.
- [x] Enrich only exact unique Glottolog 5.4 spoken ISO 639-3 matches; preserve unmatched codes without guessing.
- [x] Add a reproducible local generator pinned to upstream Git blob SHA-1 values and regression tests.
- [ ] Map model identifiers against the current IANA Language Subtag Registry and CLDR 49 without collapsing distinct language subtags into macrolanguages.
- [ ] Benchmark Sherpa-ONNX Omnilingual 300M CTC int8 as an offline phrase/utterance candidate on Windows, macOS and Linux CPU-only hardware.
- [ ] Complete artifact-specific redistribution, runtime, conversion, native dependency and model-weight rights review.
- [ ] Record representative speaker evaluation and recognition metrics per language/script before enabling any language pack for automatic first-install selection.


## Phase 8 — First-install language detection and shared resource selection

- [x] Add an Electron main-process adapter that reads only the ordered OS preferred-language list after Electron is ready.
- [x] Add a Rust BCP 47 resolver that preserves preference order, script/region distinctions and distinct language identities; ambiguous matches require user choice.
- [x] Add a metadata-only selector that preselects only one uniquely matching, reviewed and already-approved local pack after platform, recognition-mode, RAM and storage checks.
- [ ] Wire the adapter and resolver through the compiled native bridge in the packaged desktop application.
- [ ] Validate preferred-language detection on Windows, macOS and Linux packaged builds.
- [ ] Implement the visible first-install choice, user override, persistent preference and unsupported-locale fallback.
- [ ] Parse and verify the signed local pack manifest and trusted keyring before selection; upstream language-list entries alone are never eligible.
- [ ] Implement Brightdesk-controlled download, hash/signature checks, atomic installation, interruption recovery and rollback.
- [ ] Install a pack once in a shared per-user resource store and reuse it across all ten products.
- [ ] Complete offline, low-storage, permission, accessibility and cross-platform acceptance tests.
