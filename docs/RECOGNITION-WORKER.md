# Recognition worker pipeline

**Status:** provider-neutral worker bridge implemented in draft PR #11. The CPAL microphone adapter and real speech-recognition model are not yet connected.

## Responsibility boundary

The capture callback and recognizer remain separate:

1. The backend owns one SPSC producer and publishes bounded mono f32 samples.
2. A dedicated worker thread owns the matching SPSC consumer.
3. The worker drains at most one configured input block per call.
4. One streaming LinearResampler converts from the device's actual sample rate to the recognizer request's sample rate.
5. The worker passes a borrowed mono f32 AudioChunk to the capability-validated LocalRecognitionSession.
6. Transcript segments are returned to the caller. The worker does not store, log, persist, or transmit audio or transcript text.

The worker does not create a thread, access a microphone, or load a model. The product/control layer owns worker scheduling and capture lifecycle.

## Bounded processing

The constructor rejects a zero input sample rate, a zero or oversized input block, and recognizer requests that are not mono f32 PCM. It computes a conservative output scratch capacity before starting the recognizer session. Both scratch buffers are allocated once. Output capacity is capped by the existing 1,048,576-sample audio limit.

The worker uses the recognizer's public start_session method, so language, mode, sample format, sample rate, channel count, and model capability checks happen before audio is sent to the provider.

process_next drains one bounded block. An empty ring does not produce an empty recognizer chunk. Resampler phase and filter state are retained between calls, so dividing a continuous stream into different worker block sizes does not reset the conversion.

If resampling or recognition fails after samples have been consumed, the worker cancels its session and becomes terminal rather than presenting the operation as safely retryable.

## Shutdown

Stop and release the capture stream before calling finish. This prevents new samples from being published while the worker drains the remaining ring contents.

finish drains all queued blocks, flushes the resampler's final interval, and finalizes the recognizer. cancel and dropping an unfinished worker cancel the recognition session. Repeated close operations are not allowed to restart or reuse the worker.

## Verification status

Six integration tests and three worker-module unit tests use the feature-gated NoopRecognizer. They cover capture-ring drainage, resampling, phase continuity across chunk boundaries, shutdown draining, empty polling, preflight capacity validation, cancellation/drop cleanup, and clearing temporary scratch audio.

These tests exercise the bridge and the recognizer contract, not speech recognition accuracy. The no-op provider deliberately stores no audio and emits no transcript.

The complete audio test inventory is now 114 written tests: 31 bounded-buffer unit tests, 17 device-catalogue tests, six discovery tests, 20 resampler tests, 11 SPSC tests, 20 fake-backend capture tests, six recognition-worker integration tests, and three recognition-worker unit tests. They have not yet been compiled or executed successfully. The exact-head private workflow remains pending without allocated jobs; no formatting, compile, test, Clippy, microphone, or model-inference pass is claimed.

## Remaining work

- Verify this bridge with the pinned Rust 1.99.1 toolchain.
- Implement the CPAL 0.18.2 input adapter and connect its callback producer to this worker.
- Verify device permissions, stream lifecycle, and real hardware on each supported operating system.
- Add an approved offline recognizer and model-resource path, then verify real transcript output and multilingual quality.
