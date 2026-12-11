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

## Automatic local noise processing

The high-level `DictationSession::open()` path defaults to local `Automatic` noise processing. The current implementation uses the pinned `sonora-ns` 0.3.0 WebRTC noise suppressor at its Low 6 dB setting for mono 16 kHz f32 recognition input. It runs on the recognition worker, not inside the real-time microphone callback.

The processor accepts arbitrary worker chunk boundaries and joins them into 10 ms (160-sample) frames. Brightdesk uses normalised f32 PCM while the low-level Sonora processor expects FloatS16 units, so the adapter scales into FloatS16 units before analysis/processing and scales back afterwards. The final partial frame is zero-padded internally on normal stop but only the original sample count is sent to recognition. Cancel and terminal automatic timeout discard any unfinalised partial frame.

This is a useful first noise-reduction stage, not a complete environment-adaptive system. The internal noise estimate adapts over the running stream, but this integration keeps one fixed Low suppression strength. It does not detect a clean room and bypass the filter, classify individual noise sources, dynamically select suppression strengths, or implement transient suppression, Voice Isolation, AGC or AEC. Other recognition sample rates use the original unprocessed path. The public session API also permits an explicit `Off` override.

Do not claim that all background sounds can be removed or that clean speech is unaffected until the processor has been benchmarked against dry audio on quiet speech and representative noisy recordings. The engine must keep listening during normal silence/noise and must never play warning sounds.

## Audio-quality findings without stopping dictation

The core recognizer contract exposes a separate, non-terminal audio-quality snapshot. A local provider may identify background noise, no microphone signal, input that is too loud or too quiet, or speech that is too fast or too slow. The worker includes the current findings in `RecognitionWorkerBatch::audio_quality_issues()`, including on an empty audio queue. A provider that does not support these checks returns an empty list by default. Each batch is a complete current-state snapshot: changed conditions replace the previous findings, and an empty snapshot clears prior findings.

The snapshots are deliberately independent of the session lifecycle. A quality change from quiet to noisy, louder input, competing speech, and back to quiet must not close the recognizer, stop capture, change the Dictation button, or discard transcript text. The product may show one small status hint and clear it when the issue is gone. An empty transcript or a quiet pause alone must never be converted into a “no microphone signal” warning; that classification must come from a real provider or local audio analyser.

The desired longer-term experience is environment-aware processing that preserves clean speech, responds to different kinds of noise and changes smoothly as the surroundings change. The current PR provides a first low-level local noise-suppression stage, but no environment classifier or automatic strength switching. Measure the current suppressor against dry audio for quiet speech, steady noise, sudden transients, competing voices, reverberation, wind/handling noise and mixed environments before changing the default or claiming broader coverage.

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

The PR #44 branch now contains 20 dictation-session integration tests and seven focused noise-processing tests. The new coverage includes Automatic mode selection, quiet-silence passthrough, arbitrary input chunk boundaries, final partial-frame flushing, normalised-float/FloatS16 scaling bounds, measurable stationary-noise reduction, changing quiet/noisy/quiet input without resetting the processor, Off-mode passthrough, explicit Dictation Off override, and keeping the Dictation lifecycle independent of quality changes. These tests are written but have **not** been compiled or executed.

The Cargo.lock registry source/checksum entries were checked against the official crates.io index, including Sonora 0.3.0 and `cpufeatures` 0.3.2. The lockfile was edited without Cargo; it still needs regeneration/validation using the pinned Rust 1.100.1 toolchain. Formatting, compilation, focused tests, workspace tests and Clippy are **not verified**. No PR check runs are present on the latest head. No physical microphone, approved speech model, Windows/macOS/Linux noise-quality comparison, or customer-ready dictation result is claimed.

## Remaining work

- Connect each approved local recognizer adapter to its native terminal timeout event and verify the event semantics on Windows, macOS and Linux. Do not invent a timeout duration where the provider exposes none.
- Regenerate and verify Cargo.lock with pinned Rust 1.100.1; run formatting, focused noise/session tests, all locked workspace tests and Clippy.
- Finish the CPAL 0.18.3 adapter port and verify its exact dependency lockfile and real device capture.
- Connect a real approved offline speech model and verify actual transcription.
- Test device permissions, device loss, stream shutdown, clean-speech fidelity, stationary noise, transients, competing speakers, wind/handling and room echo on Windows, macOS and Linux.
