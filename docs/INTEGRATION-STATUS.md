# Dictation integration status

**Review date:** 10 December 2026  
**Branch:** `integration/dictation-consolidation-2026-12-10`  
**Status:** draft integration candidate; not merged to `main`; exact-head tests not verified.

## Included work

This candidate branch consolidates two independent source contributions while preserving the current `main` files and current toolchain/CI policy:

- [PR #37 — first-install language selection and language inventory](https://github.com/conz20/Brightdesk-Voice/pull/37): Electron preferred-system-language adapter, Rust BCP 47 preference resolution, metadata-only approved model-pack selection, the 1,672-entry Omnilingual ASR research inventory, schema, generator, provenance documentation and regression tests.
- [PR #28 — model-pack and numeric validation hardening](https://github.com/conz20/Brightdesk-Voice/pull/28): Unicode 15.1 default full case-fold path comparison, cross-platform path restrictions, safe-integer validation and regression tests.

The merge candidate is based on current `main` and retains the source PR heads as additional Git parents. The shared Rust core export file and the existing model-pack test file were reconciled against the current `main` versions rather than replacing the newer changes wholesale.

## Deliberately held out: microphone adapter

[PR #30 — CPAL 0.18.2 microphone capture adapter](https://github.com/conz20/Brightdesk-Voice/pull/30) remains a separate draft. The branch version of `crates/brightdesk-voice-audio/src/capture.rs` changes the capture error counter and state publication in a way that overlaps newer `main` changes. Current `main` now uses a combined atomic diagnostics snapshot for capture state and error information; the PR branch still uses separate state/error/counter atomics.

The CPAL adapter must be ported to the current `CaptureSession` and diagnostics interfaces, and its tests adjusted, before it is included. Do not take the older PR version of `capture.rs` over current `main`, and do not treat source inspection as a compile result. Keep PR #30 and all its work intact.

## Workflow and cost controls

The candidate retains the current `main` foundation workflow:

- Standard GitHub-hosted `ubuntu-latest` runner.
- Manual dispatch only.
- Explicit boolean confirmation that included Actions compute is available; default is false.
- No self-hosted runner, paid overage, public-repository workaround or personal-computer dependency.
- Read-only repository permission.

The workflow's required-file list has been expanded to include the new language-selection, research-inventory, Unicode and regression-test files. The workflow has not been run for this candidate.

## Current facts and limitations

- The pinned versions remain Node.js 26.14.0 LTS and Rust 1.100.1 stable.
- The 363-entry BCP 47 recognition catalogue has zero `verified` and zero `usable-with-limitations` language entries. No Brightdesk language-support claim is created by the upstream research inventory.
- The 1,672 Omnilingual entries are source-specific language/script identifiers and 7B LLM-ASR evaluation metadata. They are not canonical BCP 47 tags, do not establish recognition support, and are not eligible for first-install model selection.
- First-install OS language is a convenience default, not proof of the language being spoken. Model selection is metadata-only and accepts only an already-approved local model pack.
- The pinned upstream `lang_ids.py` file carries a BSD-style header while the upstream repository-level licence is Apache-2.0. This remains `requires-reconciliation`; no redistribution permission is inferred.
- The CPAL dependency and microphone adapter are not included in this candidate. The CPAL Cargo.lock regeneration and native dependency/licence review remain outstanding in PR #30.

A source review identified and corrected a preference-ordering gap in the metadata-only selector: exact and generic matches now retain the operating-system preference index, and the selector narrows candidates to the first preference within the selected match class before deciding whether a user choice is required. Three additional regression tests were added for first exact preference, first generic fallback preference, and ambiguity between multiple packs for the same first preference. The candidate contains 30 additional Rust tests beyond the 201 counted on `main` (231 written Rust tests total across both crates). They are written but **not executed** on this candidate.

## Verification status

**Not verified:** Node.js regression tests, JSON Schema runtime validation, Rust formatting, Rust compilation, Cargo tests, Clippy, native builds, model inference, real microphone capture, language quality, and Windows/macOS/Linux hardware acceptance have not been demonstrated on this candidate head.

The next safe gates are to review the candidate diff, confirm the branch's file inventory and provenance notices, generate any required lockfile only with the pinned Cargo toolchain after a dependency is admitted, and run the manual GitHub-hosted workflow only after the owner confirms included compute is available. Do not merge or mark any test as passing before exact-head evidence exists.
