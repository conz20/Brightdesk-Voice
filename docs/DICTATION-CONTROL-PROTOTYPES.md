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

The product owns the actual button, accessible labeling, focus, session-owner validation and editor insertion. This Rust enum does not open a microphone, create a session or send a command. A product must invoke the same state transition from its native button's mouse and keyboard/assistive-technology activation.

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

The original implementation and tests are copied unchanged from the previously hosted-verified PR #47 source. That earlier PR's Rust suite passed 266 tests under Rust 1.100.1, but this new current-CPAL branch has not yet had its own exact-head compilation, formatting, test or Clippy run. The earlier PR's Node check used Node.js 26.15.0, not Brightdesk's pinned 26.14.0; this branch must use the current approved toolchain when the hosted validation is available.

The next integration stage is to connect one toggle to the shared Rust dictation-session lifecycle and the trusted native bridge, then prove a single product surface before extending to the other nine. No customer product consumes these prototypes yet.
