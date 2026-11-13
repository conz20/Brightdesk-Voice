# Bounded sample buffer contract

**Status:** prototype implementation under review. Not yet validated on an audio device or in a successful CI run.

## Purpose

Provide bounded temporary sample storage between future audio capture, processing, and playback stages. The primitive must be safe Rust and must not require any runtime dependency.

## Capacity and memory

- Samples are stored as a plain ordered sequence of `f32` values. This primitive does not define a channel count, sample rate, or channel layout; callers own that format metadata.
- Capacity is fixed when the buffer is constructed.
- Storage is allocated once; push operations never resize or allocate additional sample storage. Signed 16-bit PCM and interleaved multi-channel PCM can be converted directly into the ring buffer without allocating a temporary sample vector.
- Push/pop copy contiguous slices in up to two segments when the ring wraps. The copy work remains proportional to the number of samples moved.
- Capacity must be greater than zero and cannot exceed 1,048,576 samples (4 MiB of sample payload).
- The buffer does not persist, log, transmit, or otherwise export its contents.

## Callback-facing behavior

- The original `BoundedSampleBuffer` uses non-blocking `Mutex::try_lock` access through `try_push`, `try_push_i16`, the interleaved conversion methods, and `try_pop`. A separate `SpscSampleBuffer` is available for a single capture producer and single worker consumer; its `SpscProducer::try_push*` and `SpscConsumer::try_pop` methods use atomic slots and do not take a mutex.
- A write is all-or-nothing. Signed 16-bit PCM maps -32768 to -1.0 and 32767 to 32767/32768. Interleaved input is downmixed to mono using the arithmetic mean of each frame's channels. Channel count must be greater than zero and the input must contain complete frames. Non-finite f32 input is rejected before writing.
- If there is not enough capacity, reject the entire block and increment the dropped-sample counter by the number of output mono samples rejected. For a multi-channel frame this is one sample per frame, not one count per source channel.
- For the mutex-backed buffer, contention and poisoned locks return immediately; a rejected write records the whole block as dropped. The SPSC producer has no lock-contention or poison result; a full ring rejects the complete block and increments its rejected-sample counter.
- A read copies at most the number of samples requested and available.
- A read on an empty buffer returns zero and does not modify the caller's output.
- Buffer statistics are also read without waiting.

## Sample-rate conversion

The separate `LinearResampler` converts mono f32 PCM between non-zero sample rates:

- It uses linear interpolation and a 128-bit integer phase accumulator to preserve fractional timing across consecutive input chunks.
- Call required_output_samples before process to size the caller-owned output slice. Processing is all-or-nothing when output capacity is insufficient; an error does not advance stream state.
- The caller must downmix multi-channel audio to mono first. Before interpolation, downsampling applies an eighth-order Butterworth low-pass filter with a cutoff at 45% of the output sample rate; equal-rate conversion and upsampling do not apply this filter.
- Call finish once capture ends. It holds the final input sample through the remaining output interval so the output duration is completed; reset starts a new stream.
- The implementation allocates no sample storage during process or finish.

This is an initial anti-aliased conversion stage, not a release-verified resampling implementation. The Butterworth filter reduces content above the output Nyquist limit, but its frequency response, transient behavior, CPU cost, and quality across all supported rate pairs still require independent measurement on target hardware.

The 20 resampler integration tests cover equal-rate identity, 3:1 downsampling, 2:1 upsampling, 44.1-to-48 kHz timing, continuity across chunks, anti-alias attenuation of a 12 kHz tone when converting 48 kHz to 16 kHz, filter continuity across chunk boundaries, output-capacity failures, non-finite input, empty streams, reset, invalid rates, count overflow, and stream finalization. They are written but have not been compiled or executed successfully.

## SPSC capture-to-worker ring

`SpscSampleBuffer` provides a separate fixed-capacity ring for one audio-capture producer and one recognition-worker consumer:

- Construct the ring once and call `split` once to obtain the unique, non-cloneable producer and consumer endpoints.
- Each endpoint requires mutable access. The API therefore prevents safe Rust callers from sharing one producer or one consumer endpoint concurrently.
- Each sample slot stores the `f32` bit pattern in an `AtomicU32`. The producer writes all slots in a block and publishes the new write index with Release ordering. The consumer observes the published index with Acquire ordering, copies samples, then releases capacity by publishing its read index.
- The reverse Acquire/Release hand-off prevents the producer from reusing slots before the consumer has copied them.
- The ring supports f32, signed i16, and interleaved i16/f32 downmix to mono. All storage is allocated at construction; push and pop do not allocate or take a mutex.
- A full ring rejects the entire block. The producer does not wait for the consumer; the rejected sample count is recorded.
- Diagnostic queue statistics are best-effort while the endpoints are active and are not used to decide whether a write or read is safe.

A separate `RecognitionWorker` owns the consumer endpoint on the worker side. It drains one bounded block, resamples into the recognizer's requested mono f32 format, and forwards borrowed audio chunks through the validated local-recognizer session. Its input and output scratch storage is allocated before processing. Do not run this worker from the capture callback. See [the recognition worker contract](RECOGNITION-WORKER.md) for shutdown ordering and error behavior.

This is a mutex-free SPSC transfer primitive, not a claim of hard real-time performance. It is not yet wired to CPAL, and its callback duration, atomic behavior, overflow rate, and audio discontinuity handling have not been measured on Windows, macOS, or Linux. Do not use it as a multi-producer or multi-consumer queue.

The ten SPSC integration tests cover FIFO wraparound, exact capacity and all-or-nothing overflow, non-finite rejection, i16 normalization, i16 and f32 mono downmix, incomplete-frame and zero-channel rejection, partial reads, and cross-thread producer/consumer ordering. An additional internal unit regression test verifies physical slot cursors remain correct when the monotonic sequence counters wrap at a non-power-of-two capacity. These tests are written but have not been compiled or executed successfully.

## Capture-session lifecycle boundary

The `capture` module provides a platform-neutral microphone session contract:

- `CaptureConfig` records the selected input sample format, channel count and actual device sample rate.
- `CaptureBackend` builds a paused stream and receives the unique SPSC producer plus an `Arc<CaptureHealth>` for its asynchronous error callback.
- `CaptureSession::start` explicitly starts capture. `stop` pauses and releases the stream; `cancel` and drop release the handle. Repeated stop/cancel operations are safe.
- The callback calls `ingest_interleaved_i16` or `ingest_interleaved_f32` to downmix complete input frames and publish them to the SPSC ring.
- Full-buffer drops are counted as mono samples. Health state contains only lifecycle/error codes and counters, never audio or transcript text.
- Device route changes and real-time scheduling denial are non-fatal degraded states; permission/device/host/configuration/resource errors fail the capture session.

The 20 capture integration tests use a fake backend. They cover configuration validation, paused construction, explicit start, i16/f32 ingestion, FIFO delivery, overflow accounting, malformed input rejection, route-change/degraded state, permission failure, stop/cancel idempotence, stream-start failure, pause failure and cleanup, backend-open failure, one-shot start, capacity limits, drop cleanup, a fatal callback delivered synchronously during startup, and late-callback protection during stop/cancel. They do not exercise a physical microphone.

The CPAL adapter must query supported input formats and explicitly select F32 or I16 for this initial conversion boundary. Unsupported CPAL sample formats must return a typed error; do not reinterpret sample bytes. CPAL 0.18.2 streams are created paused and require explicit `play()`. The exact dependency lockfile, platform adapter and hardware verification remain outstanding.

## Contention trade-off

The original `BoundedSampleBuffer` uses `std::sync::Mutex::try_lock`. It does not wait for the other endpoint, but it is not lock-free and can drop data under contention. Each operation still copies up to the requested block size while holding the mutex; its callback suitability and dropout rate must be measured before use in capture. The separate SPSC ring below avoids this mutex path for one producer and one consumer.

## Tests supplied

The 31 unit tests cover invalid capacities including acceptance at the configured maximum, FIFO order, wraparound, exact-capacity writes, oversized-block rejection, all-or-nothing overflow including after wraparound, dropped-sample accounting, empty writes and reads, partial reads that preserve unused output, real cross-thread lock contention for writes, reads, and statistics, poisoned-lock errors, deterministic operation sequences checked against a reference queue, i16 full-scale normalization, i16 ring wraparound, atomic i16 overflow, non-blocking i16 contention, stereo and four-channel downmix, incomplete-frame and zero-channel rejection, mono-frame overflow accounting, multi-channel ring wraparound, non-finite float rejection, and non-blocking interleaved conversion. These tests are present but are **not yet verified as passing** because GitHub Actions runner startup is still failing.

## Explicit non-goals

This primitive does not enumerate devices, request microphone permission, capture microphone input, play a test signal, provide high-quality anti-aliased resampling, perform voice conversion, replace the need for a platform capture adapter, or establish support for Windows, macOS, or Linux.
