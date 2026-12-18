# Dictation session lifecycle

**Status:** the Rust draft now owns the single Dictation-button lifecycle with the capture session. The current CPAL integration branch provides an input-device adapter, but its exact-head tests and physical-device acceptance remain outstanding. No production speech model or Electron/product bridge is implemented.

## Purpose

`DictationSession` owns one `CaptureSession`, one `RecognitionWorker` and one `DictationButtonState` so product integrations do not reconstruct shutdown ordering or duplicate the button lifecycle. `activate_button()` maps the same activation to start or stop and returns a typed result.

The caller supplies:
- A platform-specific `CaptureBackend`.
- The actual selected device `CaptureConfig`.
- A fixed SPSC ring capacity.
- A capability-checked local-recognition request and recognizer.
- A maximum worker input block size.

Opening the session constructs the capture stream paused and starts a validated local-recognizer session. It does not start microphone capture or create a worker thread.

## Lifecycle

1. **Open:** create the paused capture stream and bounded ring; validate the recognizer request and allocate worker scratch buffers.
2. **Start:** the first Dictation-button activation moves the button to Starting and attempts capture start. The session moves to Listening only after `CaptureSession::start()` succeeds. If the stream cannot start, it releases capture, cancels the prepared recognizer session and returns the button to Off.
3. **Process:** call `process_next` from the dedicated recognition worker thread while capture is Running or RunningDegraded. Calls before start or after a terminal state are rejected.
4. **Finish:** the next activation of the same button moves the state to Stopping, then stops/releases capture, drains remaining samples, flushes the resampler tail and finalizes the recognizer. Return transcript segments and any capture pause error together, so a shutdown warning does not discard already captured text. On terminal completion the button returns to Off. Finish is terminal: another finish call after successful completion or cancellation returns the existing capture state without reusing the closed recognizer.
5. **Cancel:** cancel/release capture first, then cancel recognition, clear queued ring samples and temporary worker scratch audio, and reset the button to Off.
6. **Drop:** performs the same safe capture-then-worker cancellation.

A fatal stream state is handled by releasing capture before clearing the queued ring. This avoids racing a still-live producer against a consumer that is draining the entire ring for cleanup.

## Errors and transcript handling

The session preserves typed capture and recognition errors. Transcript segments are returned unchanged from the local recognizer; this layer does not translate, normalize, rewrite, persist, or transmit the returned text.

If pausing capture reports an error, `CaptureSession` still releases its stream. The worker drains the already captured samples and finalizes recognition; `DictationFinalization` contains both the transcript segments and the pause error.

## Verification status

Eleven fake-backend integration tests cover paused open, explicit start, process-before-start rejection, ordered finish, cancellation and ring clearing, failed stream start, unsupported recognizer formats, fatal device errors, transcript retention on pause errors, duplicate-start safety, and finalizing queued audio after a fatal capture error, including the later lifecycle regressions.

The current `main` branch contains 163 written audio-crate tests and 38 core-contract tests, for **201 written Rust tests across the workspace**. These tests have not been compiled or executed successfully. Latest main workflow [43425315756](https://github.com/conz20/Brightdesk-Voice/actions/runs/43425315756) is pending with no job record yet. The preceding main run [43424477877](https://github.com/conz20/Brightdesk-Voice/actions/runs/43424477877) has a queued `self-hosted, macOS, ARM64` job (`131882399548`) with `runner_id: 0`, an empty runner name, and no executed steps. The owner previously confirmed there are zero runners registered to Brightdesk-Voice. No Rust workflow step or test outcome is available. No physical microphone, offline-model inference, or customer-ready dictation result is claimed.

## Remaining work

- Verify with the pinned Rust 1.99.1 toolchain and all locked workspace tests.
- Implement the CPAL 0.18.2 platform adapter after Cargo can generate and verify the exact dependency lockfile.
- Connect a real approved offline speech model and verify actual transcription.
- Test device permissions, device loss, stream shutdown, and audio quality on Windows, macOS, and Linux.


## Single-button activation API

The current draft exposes `DictationSession::activate_button()` and returns:

- `DictationButtonResult::Started` after capture actually starts.
- `DictationButtonResult::Stopped(DictationFinalization)` after capture releases and recognition finalizes.
- `DictationButtonResult::NoOp` for an activation during an in-flight Starting/Stopping transition.

The session's `button_state()` accessor returns the current `Off`, `Starting`, `Listening` or `Stopping` state. Start failure, fatal worker/capture failure, cancellation and shutdown cleanup return the state to Off. This is Rust-side integration only; the product still needs a trusted native bridge and one accessible UI control.
