# Recognition worker pipeline

**Status:** provider-neutral worker bridge implemented on `main`. The CPAL microphone adapter and real speech-recognition model are not yet connected.

## Responsibility boundary

The capture callback and recognizer remain separate:

1. The backend owns one SPSC producer and publishes bounded mono f32 samples.
2. A dedicated worker thread owns the matching SPSC consumer.
3. The worker drains at most one configured input block per call.
4. One streaming LinearResampler converts from the device's actual sample rate to the recognizer request's sample rate.
5. The worker passes a borrowed mono f32 AudioChunk to the capability-validated LocalRecognitionSession.
6. Transcript segments are returned to the caller. The worker does not store, log, persist, or transmit audio or transcript text. It clears processed scratch samples after each recognizer hand-off, and the SPSC consumer clears each physical ring slot before publishing it as reusable.

The worker does not create a thread, access a microphone, or load a model. The product/control layer owns worker scheduling and capture lifecycle.

The callback-ingestion helpers accept PCM only while capture is Running or RunningDegraded. A callback received while the session is Prepared, Stopped, Cancelled or Failed is rejected with NotRunning before the sample ring is touched. This is a defensive lifecycle check; the native backend must still stop/release its stream before the worker drains or clears the ring.

## Bounded processing

The constructor rejects a zero input sample rate, a zero or oversized input block, and recognizer requests that are not mono f32 PCM. It computes a conservative output scratch capacity before starting the recognizer session. Both scratch buffers are allocated once with fallible reservation; an allocation failure is returned before a recognizer session starts. Output capacity is capped by the existing 1,048,576-sample audio limit.

The worker uses the recognizer's public start_session method, so language, mode, sample format, sample rate, channel count, and model capability checks happen before audio is sent to the provider.

process_next drains one bounded block. An empty ring does not produce an empty recognizer chunk. Resampler phase and filter state are retained between calls, so dividing a continuous stream into different worker block sizes does not reset the conversion.

If resampling or recognition fails after samples have been consumed, the worker cancels its session and becomes terminal rather than presenting the operation as safely retryable.

## Local noise-processing stage

The low-level `RecognitionWorker::new()` remains an explicit dry-input path. The high-level `DictationSession::open()` uses `new_with_noise_processing_mode(..., Automatic)` by default; callers may select `Off` with the session's explicit mode API.

For the current PR #44 prototype, Automatic mode creates one persistent `sonora-ns` 0.3.0 `NoiseSuppressor` at Low 6 dB only when the recognizer requests mono f32 at 16 kHz. The worker resamples first, joins arbitrary chunks into 160-sample/10 ms frames, calls the noise estimator and suppressor, then forwards processed frames to the recognizer. Brightdesk's input is normalised f32 while Sonora uses FloatS16 units; the adapter scales by 32768 before processing and scales back afterwards.

Noise processing occurs on this worker, never in the real-time capture callback. A bounded scratch buffer allows for the less-than-one-frame carry between worker blocks. Normal finish flushes the final partial frame without extending the original sample count. Cancel and terminal automatic timeout discard any unfinalised partial frame. The processor and scratch audio are cleared on worker termination.

This is a low-level adaptive noise estimator at one fixed Low setting, not a sound-source classifier. It does not bypass clean input, switch suppression levels as the environment changes, or implement transient filtering, Voice Isolation, AGC or AEC. Non-16 kHz recognition formats currently bypass the suppressor unchanged. Measure clean-speech fidelity and noisy-speech quality before considering wider activation.

## Shutdown

Stop and release the capture stream before calling finish. This prevents new samples from being published while the worker drains the remaining ring contents.

finish drains all queued blocks, flushes the resampler's final interval, and finalizes the recognizer. Call cancel only after stopping or cancelling the capture stream. Explicit cancel drains and clears the remaining bounded ring before returning. A processing error closes the recognizer immediately; after stopping capture, the owner should call cancel to clear any queued samples. Dropping an unfinished worker cancels the recognizer and clears its scratch buffers without waiting on a live producer, so the capture owner must still release the stream. Repeated close operations are not allowed to restart or reuse the worker.

## Verification status

The PR #44 branch contains 20 dictation-session integration tests and seven dedicated noise-processor tests. They are written but have not been compiled or run.

The `main` branch baseline contains **201 written Rust tests** across the audio and core crates. PR #44 adds the dictation/session changes, six dedicated noise-processor tests and one explicit-Off integration test; the branch's new tests have not been compiled or executed. The noise tests cover Off passthrough, 16 kHz frame validation, arbitrary chunk boundaries, silence, stationary-noise reduction, changing quiet/noisy/quiet conditions, finite bounded output and retryable buffer/input validation.

These tests exercise pipeline mechanics and a deterministic synthetic noise fixture, not human speech recognition quality. They are not evidence that a physical microphone or real room has passed acceptance. Cargo.lock has registry sources and checksums from the official crates.io index, including current `cpufeatures` 0.3.2, but it was edited without Cargo and must be regenerated/verified using pinned Rust 1.100.1. Formatting, compilation, focused tests, workspace tests and Clippy are **not verified**. There are no check runs on the current PR head.

## Remaining work

- Verify this bridge with pinned Rust 1.100.1 and regenerate/validate Cargo.lock.
- Complete the CPAL 0.18.3 input adapter and connect its callback producer to this worker.
- Verify device permissions, stream lifecycle, and real hardware on each supported operating system.
- Add an approved offline recognizer and model-resource path, then verify real transcript output and multilingual quality.
