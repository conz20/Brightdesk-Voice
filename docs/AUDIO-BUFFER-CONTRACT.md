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

- Use non-blocking try-lock access through try_push, try_push_i16, try_push_interleaved_i16_mono, try_push_interleaved_f32_mono, and try_pop; never wait for the other endpoint.
- A write is all-or-nothing. Signed 16-bit PCM maps -32768 to -1.0 and 32767 to 32767/32768. Interleaved input is downmixed to mono using the arithmetic mean of each frame's channels. Channel count must be greater than zero and the input must contain complete frames. Non-finite f32 input is rejected before writing.
- If there is not enough capacity, reject the entire block and increment the dropped-sample counter by the number of output mono samples rejected. For a multi-channel frame this is one sample per frame, not one count per source channel.
- If a lock is contended or poisoned, return immediately; a write records the entire block as dropped.
- A read copies at most the number of samples requested and available.
- A read on an empty buffer returns zero and does not modify the caller's output.
- Buffer statistics are also read without waiting.

## Contention trade-off

This implementation uses std::sync::Mutex::try_lock. It is non-blocking from the caller's perspective, but it is not lock-free. Under contention, audio data may be dropped rather than waiting. Each operation still copies up to the requested block size while holding the mutex; the configured maximum is not a recommended callback block size. Its callback cost and dropout rate must be measured on real hardware before it is approved for use in the audio callback path.

## Tests supplied

The 31 unit tests cover invalid capacities including acceptance at the configured maximum, FIFO order, wraparound, exact-capacity writes, oversized-block rejection, all-or-nothing overflow including after wraparound, dropped-sample accounting, empty writes and reads, partial reads that preserve unused output, real cross-thread lock contention for writes, reads, and statistics, poisoned-lock errors, deterministic operation sequences checked against a reference queue, i16 full-scale normalization, i16 ring wraparound, atomic i16 overflow, non-blocking i16 contention, stereo and four-channel downmix, incomplete-frame and zero-channel rejection, mono-frame overflow accounting, multi-channel ring wraparound, non-finite float rejection, and non-blocking interleaved conversion. These tests are present but are **not yet verified as passing** because GitHub Actions runner startup is still failing.

## Explicit non-goals

This primitive does not enumerate devices, request microphone permission, capture microphone input, play a test signal, resample audio, perform voice conversion, or establish support for Windows, macOS, or Linux.
