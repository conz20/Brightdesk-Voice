# Dictation control prototypes

**Status:** provider-neutral Rust prototypes implemented with focused tests; exact-head execution is still required. No product UI or native bridge is implemented by these files.

## Single-button lifecycle model

The `brightdesk-voice-core::dictation_button` module models one accessible Dictation toggle:

- `Off` + activation → `Starting` and a Start action.
- `Starting` ignores further clicks until a real started/failure event.
- `Listening` + activation → `Stopping` and a Stop action.
- `Stopping` ignores further clicks until a real stopped/failure event.
- Only the host's confirmed started event moves the button to Listening.
- Failure, cancellation, target loss and shutdown return the state to Off.
- Stale started/stopped events cannot move an unrelated state.

The product owns the actual accessible button, focus, session-owner validation and editor insertion. The core enum now feeds `brightdesk-voice-audio::DictationSession`, which owns that state alongside capture/recognition and exposes `activate_button()` for the trusted host. The host must invoke that one operation from the product's native button activation. The Rust state model does not create a product UI or editor target.

## Literal-first spoken command proposals

The `brightdesk-voice-core::commands` module contains a deliberately small deterministic parser:

- Dictation mode is the default and returns the original utterance unchanged.
- Command evaluation requires an explicit Commands mode.
- Only exact allowlisted phrases in `en-AU` are considered: comma, full stop, question mark, exclamation mark, colon, semicolon, new line, new paragraph and stop dictation.
- The caller must supply a recognition confidence and a positive, calibrated threshold for the exact model/locale pair.
- Missing confidence, missing/zero threshold, low confidence, unsupported locale, unknown phrases and natural sentences containing command words all stay literal text.
- Results are typed proposals only. This module cannot edit a document, move focus, perform OS actions or invoke shell commands.

The current allowlist is a prototype, not a shipped voice-command feature. It has no production recognizer connection, calibrated threshold, UI mode, locale settings, insertion target or undo integration. Do not enable Commands mode for an uncalibrated model.

## Tests and next gate

The focused test files are:

- `crates/brightdesk-voice-core/tests/dictation_button.rs`
- `crates/brightdesk-voice-core/tests/spoken_commands.rs`

They cover lifecycle transitions, duplicate/stale button events, default literal behavior, explicit command mode, allowlist, confidence fallback, locale restrictions and protection against command-like natural sentences.

The core parser/button modules and their original focused tests are copied unchanged from the previously hosted-verified PR #47 source. Five additional audio-session integration tests now verify the button is Off after open, only reports Listening after capture starts, stops through the same activation, resets after start failure and resets on cancellation. The earlier PR #47 Rust suite passed 266 tests under Rust 1.100.1, but this new current-CPAL/session branch has not yet had its own exact-head compilation, formatting, test or Clippy run. The earlier PR's Node check used Node.js 26.15.0, not Brightdesk's pinned 26.14.0; this branch must use the current approved toolchain when the hosted validation is available.

The Rust session now owns the one-button lifecycle. The next integration stage is to expose `activate_button()` through the trusted native bridge, then prove a single product editor surface before extending to the other nine. No customer product consumes this bridge yet.
