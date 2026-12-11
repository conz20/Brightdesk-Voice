# Dictation session lifecycle

**Status:** the Rust draft coordinates capture, recognition and the single-button lifecycle. It supports recognizer-reported automatic timeout events, but no production recognizer currently emits that event. A physical microphone/backend and real speech model are not yet verified.

## Purpose

`DictationSession` owns one `CaptureSession` and one `RecognitionWorker` so product integrations do not have to reconstruct the shutdown ordering themselves.

The caller supplies:
- A platform-specific `CaptureBackend`.
- The actual selected device `CaptureConfig`.
- A fixed SPSC ring capacity.
- A capability-checked local-recognition request and recognizer.
- A maximum worker input block size.

Opening the session constructs the capture stream paused and starts a validated local-recognizer session. It does not start microphone capture or create a worker thread.

## Lifecycle

1. **Open:** create the paused capture stream and bounded ring; validate the recognizer request and allocate worker scratch buffers.
2. **Start:** explicitly start capture. If the stream cannot start, release it and cancel the prepared recognizer session.
3. **Process:** call `process_next` from the dedicated recognition worker thread while capture is Running or RunningDegraded. Each call processes at most one bounded audio block and also polls the recognizer for a terminal event, including when the audio ring is empty. Calls before start or after a terminal state are rejected.
4. **Automatic timeout:** when the recognizer reports `RecognitionSessionEvent::AutomaticTimeout`, stop/release capture immediately, discard samples queued after that terminal event, finish the recognizer, and reset the Dictation button to Off. `take_automatic_finalization` returns the completed final transcript segments once; provisional segments are excluded. The product can show a brief non-blocking automatic-timeout status and map the terminal event to `stopped` with reason `automatic-timeout`.
5. **Finish:** stop and release capture first, drain remaining samples, flush the resampler tail, then finalize the recognizer. Return transcript segments and any capture pause error together, so a shutdown warning does not discard already captured text. Finish is terminal: another finish call after successful completion or cancellation returns the existing capture state without reusing the closed recognizer.
6. **Cancel:** cancel/release capture first, then cancel recognition and clear queued ring samples, temporary worker scratch audio, and any automatic-timeout finalization the product has not yet collected. This prevents late text from being delivered to a replacement insertion target.
7. **Drop:** performs the same safe capture-then-worker cancellation.


A fatal stream state is handled by releasing capture before clearing the queued ring. This avoids racing a still-live producer against a consumer that is draining the entire ring for cleanup.

## Audio-quality findings without stopping dictation

The core recognizer contract exposes a separate, non-terminal audio-quality snapshot. A local provider may identify background noise, no microphone signal, input that is too loud or too quiet, or speech that is too fast or too slow. The worker includes the current findings in `RecognitionWorkerBatch::audio_quality_issues()`, including on an empty audio queue. A provider that does not support these checks returns an empty list by default. Each batch is a complete current-state snapshot: changed conditions replace the previous findings, and an empty snapshot clears prior findings.

The snapshots are deliberately independent of the session lifecycle. A quality change from quiet to noisy, louder input, competing speech, and back to quiet must not close the recognizer, stop capture, change the Dictation button, or discard transcript text. The product may show one small status hint and clear it when the issue is gone. An empty transcript or a quiet pause alone must never be converted into a “no microphone signal” warning; that classification must come from a real provider or local audio analyser.

The desired customer experience is environment-aware Automatic processing: bypass extra filtering for clean speech; select the least aggressive tested local noise processing for a confirmed noisy condition; adjust smoothly when noise changes; and return to the clean path when the environment settles. The worker contract in this PR only carries content-free quality snapshots; it does not yet implement the denoiser or prove that any particular noise can be removed. A future processor must run outside the real-time capture callback, use bounded buffers, and be measured with clean speech, steady noise, sudden transients, competing voices, reverberation, wind/handling noise and mixed environments.

No beeps or warning sounds are produced for noise, silence, input level, speech pace, or recognition misses. A separate optional start/stop accessibility cue may be considered, but only as a user-controlled aid and never as the sole state indication. Local microphone checking/noise filtering must never retain or upload PCM.

## Errors and transcript handling

The engine keeps typed failures for engineering and host handling, but they must not be confused with ordinary dictation outcomes.

- Silence, a pause, an empty result, an unrecognised phrase, a low-confidence phrase, and a normal phrase boundary are expected runtime conditions. They do not become an error, do not open an error dialog, and do not stop a healthy session.
- Normal user stop and recognizer-reported automatic timeout are successful completion. The same button returns to Off. Automatic timeout may produce a brief, non-blocking completion status; it is never reported as a failure.
- Capture or recognition degradation is a diagnostic condition. It should not create a modal error. The product may provide a quiet notice only when the fault has a confirmed impact on captured speech.
- A user-facing error is reserved for a genuine failure that prevents the session from starting or continuing, or for a host-supervised component confirmed crashed or unresponsive. A slow but progressing worker and an empty audio queue are not proof of a freeze.
- The trusted host must supervise worker liveness independently of audio activity. Do not infer a freeze from silence and do not choose an arbitrary freeze duration; establish the watchdog policy through measured tests and document it before implementation.
- For a genuine failure, release capture, stop recognition safely, preserve accepted final segments where possible, clear only provisional/uncommitted output, and return the button to Off. The product shows one plain-language explanation and a useful next step; raw exception text and stack traces remain in diagnostics, never in customer UI.

Normal transcript batches are returned unchanged from the local recognizer; this layer does not translate, normalize, rewrite, persist, or transmit the returned text. The automatic-timeout finalization accessor returns only segments marked final, so provisional words cannot be committed by mistake.

If pausing capture reports an error, `CaptureSession` still releases its stream. The worker drains the already captured samples and finalizes recognition; `DictationFinalization` contains both the transcript segments and the pause error. This shutdown problem is retained for engineering/host handling, but must not discard already accepted text.

## Verification status

The integration tests now also cover recognizer-reported timeout while audio is queued, timeout polling when no new audio is available, provisional-text exclusion, ordinary phrase results that leave dictation listening, an empty healthy input queue that keeps dictation Listening without returning an error, provider-reported background-noise/no-microphone-signal quality hints that do not stop capture, changing quality snapshots that update and clear as the environment changes without interrupting dictation, cancellation that clears an unclaimed timeout finalization after target loss, and preserving accepted final text when capture pause reports an error. These tests are written but have not been compiled or executed.

The current `main` branch contains 163 written audio-crate tests and 38 core-contract tests, for **201 written Rust tests across the workspace**. These tests have not been compiled or executed successfully. Latest main workflow [43425315756](https://github.com/conz20/Brightdesk-Voice/actions/runs/43425315756) is pending with no job record yet. The preceding main run [43424477877](https://github.com/conz20/Brightdesk-Voice/actions/runs/43424477877) has a queued `self-hosted, macOS, ARM64` job (`131882399548`) with `runner_id: 0`, an empty runner name, and no executed steps. The owner previously confirmed there are zero runners registered to Brightdesk-Voice. No Rust workflow step or test outcome is available. No physical microphone, offline-model inference, or customer-ready dictation result is claimed.

## Remaining work

- Connect each approved local recognizer adapter to its native terminal timeout event and verify the event semantics on Windows, macOS and Linux. Do not invent a timeout duration where the provider exposes none.
- Verify with the pinned Rust 1.99.1 toolchain and all locked workspace tests.
- Implement the CPAL 0.18.2 platform adapter after Cargo can generate and verify the exact dependency lockfile.
- Connect a real approved offline speech model and verify actual transcription.
- Test device permissions, device loss, stream shutdown, and audio quality on Windows, macOS, and Linux.
