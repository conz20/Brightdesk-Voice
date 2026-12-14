# Dictation integration status

**Review date:** 11 December 2026  
**Branch:** `integration/dictation-consolidation-2026-12-10`  
**Status:** draft integration candidate; not merged to `main`; exact-head Node/Rust verification passed on 11 December 2026. Provenance, dependency admission and product/platform gates remain open.

## Included work

This candidate branch consolidates two independent source contributions while preserving the current `main` files and current toolchain/CI policy:

- [PR #37 — first-install language selection and language inventory](https://github.com/conz20/Brightdesk-Voice/pull/37): Electron preferred-system-language adapter, Rust BCP 47 preference resolution, metadata-only approved model-pack selection, the 1,672-entry Omnilingual ASR research inventory, schema, generator, provenance documentation and regression tests.
- [PR #28 — model-pack and numeric validation hardening](https://github.com/conz20/Brightdesk-Voice/pull/28): Unicode 15.1 default full case-fold path comparison, cross-platform path restrictions, safe-integer validation and regression tests.

The merge candidate is based on current `main` and retains the source PR heads as additional Git parents. The shared Rust core export file and existing model-pack test file were reconciled against current `main` rather than replacing newer changes wholesale.

## Deliberately held out: microphone adapter

Source PR [#30 — CPAL 0.18.2 microphone capture adapter](https://github.com/conz20/Brightdesk-Voice/pull/30) remains open/draft as original source history. Its adapter and stronger callback-safety safeguards are carried onto current `main` in [draft integration PR #42](https://github.com/conz20/Brightdesk-Voice/pull/42), which now pins CPAL 0.18.2.

PR #42 includes:
- One atomic diagnostics snapshot for capture state, last error and first failure reason.
- An in-flight callback lease around F32/I16 ring ingestion and callback-drain waits before stream release on stop/cancel/failed-start/drop.
- Fatal content-free diagnostics for malformed callback PCM.
- The CPAL 0.18.2 input adapter, explicit device selection/default-device revalidation, and twenty adapter test cases.
- Ten additional capture-health/lifecycle regression cases and the current-main saturating counter updates.

PR #42 remains open, draft and unmerged. Cargo 1.100.1 generated the CPAL 0.18.2 lockfile on GitHub-hosted Ubuntu. The final verified source head `11239f6ce9bf3b8ccaedfe439d29added41ccd4d` passed exact-head validation in [Brightdesk-Assets workflow run #18](https://github.com/conz20/Brightdesk-Assets/actions/runs/48784462839): formatting passed, **234 tests passed / 0 failed / 0 ignored across 14 test suites**, and Clippy passed with warnings denied. This verifies automated Linux builds/tests only; no physical microphone or Windows/macOS/Linux hardware pass is verified. CPAL's full transitive/native licence, security and network-blocked offline-build review remain open. Do not merge source PR #30 separately from port PR #42. Remaining work is tracked in [issue #41](https://github.com/conz20/Brightdesk-Voice/issues/41).

## Workflow and cost controls

The candidate retains the current `main` foundation workflow:

- Standard GitHub-hosted `ubuntu-latest` runner.
- Manual dispatch only.
- Explicit boolean confirmation that included Actions compute is available; default is false.
- No self-hosted runner, paid overage, public-repository workaround or personal-computer dependency.
- Read-only repository permission.

The private repository foundation workflow remains manual-only and still requires the owner's explicit included-compute confirmation if used. This candidate was instead validated through the separate GitHub-hosted Brightdesk-Assets harness on 11 December 2026; no self-hosted runner or user computer was used.

## Current facts and limitations

- The pinned versions remain Node.js 26.15.0 LTS and Rust 1.100.1 stable.
- The 363-entry BCP 47 recognition catalogue has zero `verified` and zero `usable-with-limitations` language entries. No Brightdesk language-support claim is created by the upstream research inventory.
- The 1,672 Omnilingual entries are source-specific language/script identifiers and 7B LLM-ASR evaluation metadata. They are not canonical BCP 47 tags, do not establish recognition support, and are not eligible for first-install model selection.
- First-install OS language is a convenience default, not proof of the language being spoken. Model selection is metadata-only and accepts only an already-approved local model pack.
- The pinned upstream `lang_ids.py` file carries a BSD-style header while the upstream repository-level licence is Apache-2.0. This remains `requires-reconciliation`; no redistribution permission is inferred.
- The CPAL dependency and microphone adapter are not included in PR #40; they are tracked separately in draft PR #42. Its Cargo lockfile and exact-head Linux build/tests, formatting and Clippy have passed; CPAL transitive/native dependency, licence/security, network-blocked offline-build and hardware acceptance remain outstanding.

## Selector review and regression coverage

A source review identified and corrected a preference-ordering gap in the metadata-only selector: exact and generic matches now retain the operating-system preference index, and the selector narrows candidates to the first preference within the selected match class before deciding whether a user choice is required. Exact matches are considered before generic fallbacks; within a match class the first preferred system language wins. Multiple equally eligible packs for that same preferred language still require an explicit user choice.

Four additional regression tests cover exact-match precedence over an earlier generic fallback, first exact preference, first generic fallback preference, and ambiguity between multiple packs for the same first preference.

The exact PR #40 head `12414a31b27326c46db5a721e88efb8f1c2f96a0` passed the GitHub-hosted Node/Rust validation in [Brightdesk-Assets workflow run #10](https://github.com/conz20/Brightdesk-Assets/actions/runs/48786806360): **192 Node tests passed**, BCP 47 catalogue/schema validation passed, model-pack validation passed, Rust formatting passed, **234 Rust tests passed / 0 failed / 0 ignored across 16 suites**, and Clippy passed with warnings denied.

## Spoken-command and formatting design

A separate [spoken-command design](VOICE-COMMANDS-DESIGN.md) defines default literal-dictation mode, explicitly enabled command mode, locale-specific punctuation and formatting, a restricted editing allowlist, ambiguity fallback, product-owned actions and acceptance tests. The small deterministic parser prototype is in separate draft PR #44; it is limited to exact allow-listed `en-AU` phrases with explicit Commands mode and calibrated confidence. It is not connected to a production recognizer or product adapter.

## Product integration research — 10 December 2026

A default-branch code/documentation search was run across all ten product repositories for dictation, speech recognition and microphone integration. **Pages is the only repository in that search that surfaced existing speech-related implementation/research files.** This is a targeted search result, not proof that no relevant code exists elsewhere.

### Brightdesk Pages — first integration candidate

Pages already contains microphone-permission security groundwork. Its current `package.json` pins Electron **45.6.0**, and the exact tagged Electron 45.6.0 app documentation confirms `app.getPreferredSystemLanguages()` is available and must be called after readiness; see the [Electron 45.6.0 API documentation](https://github.com/electron/electron/blob/v45.6.0/docs/api/app.md#appgetpreferredsystemlanguages).

- [`src/preload.js`](https://github.com/conz20/Brightdesk-Pages/blob/main/src/preload.js) exposes narrow `armSpeechMicrophone()` and `disarmSpeechMicrophone()` calls. Arming requires a direct user-activation gesture before invoking the trusted main process.
- [`src/main.js`](https://github.com/conz20/Brightdesk-Pages/blob/main/src/main.js) uses a default-deny permission check/request path. It restricts the request to the main window/main frame, the Pages product, an expected local application URL, an audio-only request, and a short-lived microphone-arm window. The arm state is cleared when the window closes.
- [`tests/speech-permissions.test.js`](https://github.com/conz20/Brightdesk-Pages/blob/main/tests/speech-permissions.test.js) covers default-deny behavior, audio-only/main-frame gating, mismatched origins, the expiring arm state and the narrow preload API.
- [`docs/PAGES_OFFLINE_SPEECH_ENGINE_EVALUATION.md`](https://github.com/conz20/Brightdesk-Pages/blob/main/docs/PAGES_OFFLINE_SPEECH_ENGINE_EVALUATION.md) (reviewed 4 December 2026) recorded Sherpa-ONNX 2.0.3 as the first streaming proof-of-concept candidate at that time, with whisper.cpp 1.9.6 as an independent local audio-file transcription/accuracy comparator. Brightdesk-Voice has since advanced its current runtime evaluation to Sherpa-ONNX 2.0.4; neither repository has an admitted production engine/model, and Australian-English recognition remains unverified.
- [`docs/MICROSOFT_WORD_PARITY_MATRIX.md`](https://github.com/conz20/Brightdesk-Pages/blob/main/docs/MICROSOFT_WORD_PARITY_MATRIX.md) and [`docs/PAGES_FEATURE_COMPLETENESS_CATALOG.md`](https://github.com/conz20/Brightdesk-Pages/blob/main/docs/PAGES_FEATURE_COMPLETENESS_CATALOG.md) keep live dictation separate from audio-file transcription, require user-visible microphone state, an undoable insertion at the active caret and local/offline processing, and disallow unallowlisted shell/OS voice commands.

This is permission and research groundwork only. It does **not** capture audio, recognise speech, provide the shared Voice events, or prove final-text insertion. The first Pages adapter still needs a stable product-owned insertion lease, partial/final replacement behavior, Unicode/RTL tests, undo/redo behavior and the shared host/preload/native bridge. Inspect the current Pages editor implementation before selecting the initial target surface; do not assume that a generic DOM selection is a safe insertion anchor.

### Other nine products

The search did not surface comparable dictation-specific implementation in Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do or Workspace. Their product adapters remain unimplemented and should be built only after a working shared engine and a proven first adapter exist. Each product must retain ownership of its own visible controls, permissions messaging, editor/field target, insertion and undo behavior.

### Integration boundary

Pages' existing microphone permission arm is a product-owned authorization step. It must not be copied into the Voice engine or used as a substitute for device capture. Brightdesk-Voice owns the shared device/capture, bounded audio, local recognition and transcript event pipeline. The product's trusted host validates the user gesture/session and the product adapter applies transcript events only to its own current insertion target.

## Static inventory cross-check — 10 December 2026

The candidate branch's JSON files were parsed successfully during review: the Omnilingual candidate inventory, its JSON Schema, the BCP 47 language-coverage catalogue/schema, and the model-pack manifest schema. The Omnilingual inventory contains 1,672 entries with 1,672 unique `model_language_id` values and the four source-specific variant-suffixed identifiers preserved. It assigns no BCP 47 tags, labels all 1,672 entries as upstream claims rather than Brightdesk-verified recognition, and marks zero entries eligible for first-install automatic selection.

This was a bounded static JSON/structure cross-check only. It is **not** full JSON Schema runtime validation, the Node.js regression suite, Rust compilation/tests/Clippy, model evaluation or platform acceptance.

## Sherpa-ONNX 2.0.4 native archive metadata and verifier

A dedicated [v2.0.4 archive manifest](../data/sherpa-onnx-2.0.4-native-archives.json) records static and shared release metadata for six desktop targets (twelve assets). A separate [version-specific verifier](../scripts/verify-sherpa-onnx-2.0.4-native-archive.mjs) performs local-only file hashing; [20 regression tests](../tests/sherpa-onnx-2.0.4-native-archive.test.mjs) cover valid archives, target/linkage selection, malformed metadata, symlinks, path safety, missing/mismatched files and FIFO replacement, plus exact filename-to-target/linkage mapping.

The v2.0.4 archive verifier regression tests passed as part of the PR #40 Node suite. The digests in the manifest remain GitHub Releases API values and have not been independently recalculated from downloaded archive bytes. No archives have been downloaded or extracted, native contents/licences have not been reviewed, and Sherpa remains unadmitted. The historical v2.0.1/v2.0.3 manifest/verifiers remain version-specific and separate. See [the verification guide](SHERPA-ONNX-2.0.4-NATIVE-ARCHIVE-VERIFICATION.md).

## Local ASR integration handover

A version-specific [Sherpa-ONNX 2.0.4 Rust integration design](SHERPA-ONNX-2.0.4-RUST-ASR-INTEGRATION-DESIGN.md) is now recorded. It keeps the provider inside `brightdesk-voice-core` because its implementation hook is crate-private, maps the existing recognition worker to native online and final-only offline paths, defines model/resource and session memory bounds, and requires a network-blocked native build. This is a design milestone only; no Sherpa dependency or model is integrated, and Cargo.lock has no Sherpa dependency.

## Verification status

**Verified on exact PR #40 head:** BCP 47 catalogue/schema validation, model-pack validation, all 192 Node tests, Rust formatting, all 234 Rust workspace tests (16 suites) and Clippy with warnings denied. **Still not verified:** Sherpa native builds/admission, model inference, independent archive hashes, redistribution/licence/security approval, language accuracy, real microphone capture, and Windows/macOS/Linux hardware acceptance.

The next safe gates are to finish file-level Omnilingual licence/provenance reconciliation, review and approve model/runtime dependencies, independently verify Sherpa archive bytes and native notices, prove a network-blocked build using pre-provisioned native inputs, and then evaluate a real approved local model and physical microphone on Windows, macOS and Linux. PR #40, PR #42 and PR #44 remain draft/unmerged; their successful automated tests do not make dictation a finished customer feature.
