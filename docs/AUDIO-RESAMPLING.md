# Audio resampling contract

This document describes the provider-neutral mono sample-rate conversion stage in
`brightdesk-voice-audio`.

## Conversion behavior

- Equal-rate input is copied through the linear stage without an anti-alias filter.
- Upsampling uses linear interpolation and does not apply the downsampling filter.
- Downsampling applies an eighth-order Butterworth low-pass filter before the
  existing streaming interpolation stage.
- The low-pass filter is implemented as four second-order biquad sections with
  fixed-size state. Its cutoff is 45% of the destination sample rate, leaving a
  transition band before the destination Nyquist frequency.
- Filter coefficients and delay state use `f64`; audio input and output remain
  caller-owned `f32` slices.
- The four filter sections are stored in the resampler. No temporary sample
  buffers or heap allocations are required by `process`.
- A constant first sample primes the filter state to avoid an artificial
  startup step for a constant signal. Filter state continues across chunks and
  is cleared by `reset`.

## Error and lifecycle guarantees

- Invalid sample rates are rejected at construction.
- Non-finite input is rejected before processing.
- Output capacity is checked before either the interpolation phase or filter
  state is advanced.
- A capacity error leaves the output slice and resampler state unchanged.
- `finish` and `reset` retain their existing stream lifecycle behavior.

## Verification boundary

The regression suite includes passband/stopband signal checks, chunk-boundary
continuity, and all-or-nothing output-capacity behavior. These tests are written
but are not verified until the repository's pinned Rust 1.99.1 workflow executes
them successfully.

No hardware latency, spectral benchmark, listening test, or platform callback
suitability claim is made by this change. The device buffer still requires
separate real-time safety and hardware validation before it can be used in a
production microphone callback.
