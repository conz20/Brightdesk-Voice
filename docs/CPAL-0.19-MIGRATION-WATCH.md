# CPAL 0.19 migration watch

**Status:** forward-compatibility research only. This document does not approve CPAL 0.19, change the selected dependency, or authorize a moving-branch dependency.

## Current Brightdesk decision

Brightdesk's approved microphone I/O candidate remains the exact CPAL 0.18.2 release. Its source, dependency graph, licences, offline build, and platform behavior still have to pass the admission gates in [the 0.18.2 candidate audit](CPAL-0.18.2-CANDIDATE-AUDIT.md).

Do not depend on CPAL master or a 0.19 development snapshot. Revisit this note only when a specific 0.19 release/tag is published and the owner-approved dependency review is repeated against that immutable source.

## Upstream snapshot inspected

On 13 November 2026, the CPAL upstream master ref resolved to:

- Commit: 40ff3adea81757326debba6b2befb747a6699d50
- Commit date: 11 November 2026
- Manifest package version: 0.19.0
- Rust edition in that manifest: 2024
- Manifest source: https://github.com/RustAudio/cpal/blob/40ff3adea81757326debba6b2befb747a6699d50/Cargo.toml
- Migration guide: https://github.com/RustAudio/cpal/blob/40ff3adea81757326debba6b2befb747a6699d50/UPGRADING.md

The upstream Releases page inspected on the same date still listed CPAL 0.18.2 as the latest release. Therefore the 0.19.0 manifest above is a development snapshot, not evidence of a published release.

## API differences that affect Brightdesk-Voice

| Area | CPAL 0.18.2 | CPAL 0.19 development snapshot | Brightdesk impact |
|---|---|---|---|
| Stream start | StreamTrait::play | StreamTrait::start; play remains as a deprecated forwarding method | A future adapter should call start rather than rely on a deprecated method when warnings are denied. |
| Dropout reporting | ErrorKind::Xrun is delivered through the stream error callback | ErrorKind::Xrun is removed; CallbackInfo::xrun() is delivered with the affected data callback block | Do not copy the 0.18 error-callback mapping into a 0.19 adapter. Add a dedicated content-free data-callback xrun path. |
| Callback metadata | InputCallbackInfo and OutputCallbackInfo | One CallbackInfo type | Update adapter callback signatures if upgrading. |
| Stream timestamps | InputStreamTimestamp / OutputStreamTimestamp and capture / playback fields | One StreamTimestamp and a device field | Update any timestamp use and tests if upgrading. |
| Trait bounds | Existing built-in trait contracts | DeviceTrait and StreamTrait require Send + Sync | Re-check adapter and wrapper bounds; do not add unsafe Send/Sync implementations without a separate safety review. |
| Stop behavior | Existing play / pause transport controls | start / pause / stop; stop is a draining operation for output streams and halts capture immediately | Keep Brightdesk's explicit capture-stop and release ordering; verify semantics on each backend. |
| SampleFormat methods | Methods take a reference | Methods take self and are const | Adjust method references and closures if needed. |

### Xrun handling is the most important difference

In 0.18.2, Brightdesk's planned error callback can map ErrorKind::Xrun to the provider-neutral Xrun category. The current provider-neutral code uses Xrun code 13, a saturating content-free counter, and the RunningDegraded capture state.

In the 0.19 development snapshot, Xrun is no longer an ErrorKind. The data callback receives CallbackInfo and can inspect xrun() alongside the sample block. The migration guide explains that this ties the notification to the affected block because a separate error callback has no ordering guarantee relative to the data callback.

A future 0.19 adapter must therefore:

1. Keep the data callback bounded: no logging, allocation, file/network access, locks that can wait, or recognition inference.
2. Inspect CallbackInfo::xrun() in the same callback that receives the affected audio block.
3. Increment a dedicated saturating, content-free xrun counter through an atomic-only path; do not invent a synthetic CPAL error callback for Xrun.
4. Preserve the current fatal error callback mapping for genuine stream errors, including PermissionDenied, DeviceNotAvailable, InvalidInput, and future unknown variants.
5. Add tests that verify the block-associated xrun signal, counter saturation, degraded-state behavior, and later fatal-error handling.
6. Check the documented per-host xrun timing and support table before defining whether to accept, flag, or discard an affected audio block. Do not assume that every host reports xruns at the same point relative to the glitch.

The current CPAL 0.18.2 branch must continue using the 0.18.2 API. This note is a migration warning, not a request to implement against unreleased APIs.

## Required review before any future upgrade

A 0.19 upgrade must not be proposed solely because a development manifest exists. Before adoption:

- Confirm an official immutable release/tag and inspect its exact manifest, changelog, migration guide, and source commit.
- Obtain explicit approval for the new exact dependency version.
- Regenerate the lockfile with the pinned Brightdesk Rust toolchain.
- Review every direct, transitive, build, and target-specific dependency, native library, licence, notice, and security advisory.
- Re-prove offline builds with network access blocked and pre-provisioned, hash-verified dependencies.
- Update the adapter and provider-neutral tests for the changed callback and stream APIs.
- Run formatter, locked workspace tests, and Clippy on an approved runner.
- Test enumeration, permissions, start, callback continuity, xrun behavior, stop, device removal, and shutdown on real Windows, macOS, and Linux hosts.

## Sources inspected

- CPAL 0.18.2 release page and release notes: https://github.com/RustAudio/cpal/releases
- CPAL 0.18.2 ErrorKind API: https://docs.rs/cpal/0.18.2/cpal/enum.ErrorKind.html
- CPAL 0.19 development migration guide at inspected commit: https://github.com/RustAudio/cpal/blob/40ff3adea81757326debba6b2befb747a6699d50/UPGRADING.md
- CPAL 0.19 development ErrorKind source at inspected commit: https://github.com/RustAudio/cpal/blob/40ff3adea81757326debba6b2befb747a6699d50/src/error.rs
- CPAL 0.19 development manifest at inspected commit: https://github.com/RustAudio/cpal/blob/40ff3adea81757326debba6b2befb747a6699d50/Cargo.toml
