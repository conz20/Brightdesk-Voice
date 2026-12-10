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

## Shutdown

Stop and release the capture stream before calling finish. This prevents new samples from being published while the worker drains the remaining ring contents.

finish drains all queued blocks, flushes the resampler's final interval, and finalizes the recognizer. Call cancel only after stopping or cancelling the capture stream. Explicit cancel drains and clears the remaining bounded ring before returning. A processing error closes the recognizer immediately; after stopping capture, the owner should call cancel to clear any queued samples. Dropping an unfinished worker cancels the recognizer and clears its scratch buffers without waiting on a live producer, so the capture owner must still release the stream. Repeated close operations are not allowed to restart or reuse the worker.

## Verification status

Seven integration tests (six using the feature-gated NoopRecognizer and one using a scripted test recognizer) plus seven worker-module unit tests cover capture-ring drainage, resampling, phase continuity across chunk boundaries, shutdown draining, empty polling, bounded output preflight, format rejection, explicit cancellation and queued-ring clearing, temporary scratch cleanup including the final resampler tail, unchanged partial/final native-script transcript passthrough, and clearing the resampler's previous sample and anti-alias filter history on finish/cancel.

These tests exercise the bridge and transcript contract, not speech recognition accuracy. The no-op provider deliberately stores no audio and emits no transcript; the scripted provider returns predetermined text only to test unchanged transcript delivery.

The current `main` branch contains **163 written audio-crate tests**: 31 bounded-buffer unit tests; 17 device-catalogue tests; six discovery tests; 20 resampler tests; 13 SPSC tests (ten integration and three module-unit tests); 30 capture tests (28 fake-backend integration and two module-unit tests); eight input-configuration tests; 14 recognition-worker tests (seven integration and seven module-unit tests); 11 coordinated dictation-session integration tests; and 13 speaking-rate integration tests. The separate core contract adds **38 tests** (31 unit and seven no-op recognizer integration tests), giving **201 written Rust tests across the workspace**.

These are written tests, not passing tests. No successful formatting, compile, Rust test, or Clippy result is available yet. Latest main workflow [43425315756](https://github.com/conz20/Brightdesk-Voice/actions/runs/43425315756) is pending and has not created a job record. The preceding main workflow [43424477877](https://github.com/conz20/Brightdesk-Voice/actions/runs/43424477877) has queued job `131882399548`, labelled `self-hosted, macOS, ARM64`, with `runner_id: 0`, an empty runner name, and zero executed steps. Therefore no CI step has run; this is a runner-allocation blocker, not a source/test failure. No physical microphone or model-inference pass is claimed.

## Remaining work

- Verify this bridge with the pinned Rust 1.99.1 toolchain.
- Implement the CPAL 0.18.2 input adapter and connect its callback producer to this worker.
- Verify device permissions, stream lifecycle, and real hardware on each supported operating system.
- Add an approved offline recognizer and model-resource path, then verify real transcript output and multilingual quality.
