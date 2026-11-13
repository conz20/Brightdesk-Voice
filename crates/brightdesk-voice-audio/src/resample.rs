//! Streaming linear sample-rate conversion for mono PCM.
//!
//! The resampler uses an integer phase accumulator. It preserves phase across
//! input chunks and writes to caller-owned output storage without allocation.
//! It performs no channel mixing; downmix interleaved input to mono first.

use std::error::Error;
use std::fmt;

/// A configuration or processing error from the streaming resampler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleError {
    /// Input and output sample rates must both be non-zero.
    InvalidSampleRate,
    /// The supplied input contains NaN or infinity.
    NonFiniteInput {
        /// Index of the invalid input sample.
        index: usize,
    },
    /// The caller's output slice cannot hold the complete result.
    OutputBufferTooSmall {
        /// Number of output samples required.
        required: usize,
        /// Number of output samples available.
        available: usize,
    },
    /// The output sample count cannot be represented by usize.
    OutputCountOverflow,
    /// The stream has been finalized; call reset before processing more input.
    StreamFinished,
}

impl fmt::Display for ResampleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("input and output sample rates must be greater than zero")
            }
            Self::NonFiniteInput { index } => {
                write!(f, "input sample at index {index} is not finite")
            }
            Self::OutputBufferTooSmall { required, available } => write!(
                f,
                "resampler needs {required} output samples, but only {available} are available"
            ),
            Self::OutputCountOverflow => f.write_str("resampler output size is too large"),
            Self::StreamFinished => {
                f.write_str("resampler stream is finished; reset before processing")
            }
        }
    }
}

impl Error for ResampleError {}

/// Streaming, allocation-free linear resampler for mono f32 PCM.
///
/// Input chunks must be consecutive parts of the same mono stream. The phase
/// accumulator is integer-based, so fractional ratios do not accumulate
/// floating-point timing drift. process is all-or-nothing with respect to
/// output capacity: on an error, no samples or phase are consumed.
///
/// The final interval is held at the last sample by finish, completing the
/// requested stream duration without extrapolating a new waveform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearResampler {
    input_rate_hz: u32,
    output_rate_hz: u32,
    next_phase_numerator: u128,
    previous_sample: Option<f32>,
    finished: bool,
}

impl LinearResampler {
    /// Creates a mono resampler for the supplied input and output rates.
    pub fn new(input_rate_hz: u32, output_rate_hz: u32) -> Result<Self, ResampleError> {
        if input_rate_hz == 0 || output_rate_hz == 0 {
            return Err(ResampleError::InvalidSampleRate);
        }

        Ok(Self {
            input_rate_hz,
            output_rate_hz,
            next_phase_numerator: u128::from(input_rate_hz),
            previous_sample: None,
            finished: false,
        })
    }

    /// Returns the source sample rate in hertz.
    pub const fn input_rate_hz(&self) -> u32 {
        self.input_rate_hz
    }

    /// Returns the destination sample rate in hertz.
    pub const fn output_rate_hz(&self) -> u32 {
        self.output_rate_hz
    }

    /// Returns whether finish has finalized this stream.
    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// Calculates output capacity required to process an input chunk.
    ///
    /// This calculation does not inspect or consume audio samples. It is safe
    /// to call before selecting a caller-owned output slice.
    pub fn required_output_samples(
        &self,
        input_sample_count: usize,
    ) -> Result<usize, ResampleError> {
        if self.finished {
            return Err(ResampleError::StreamFinished);
        }
        if input_sample_count == 0 {
            return Ok(0);
        }

        let (interval_count, initial_sample) = if self.previous_sample.is_some() {
            (input_sample_count, 0_u128)
        } else {
            (input_sample_count - 1, 1_u128)
        };

        let interval_count =
            u128::try_from(interval_count).map_err(|_| ResampleError::OutputCountOverflow)?;
        let end_phase = interval_count
            .checked_mul(u128::from(self.output_rate_hz))
            .ok_or(ResampleError::OutputCountOverflow)?;

        let interval_outputs = if end_phase < self.next_phase_numerator {
            0
        } else {
            (end_phase - self.next_phase_numerator) / u128::from(self.input_rate_hz) + 1
        };

        let total = initial_sample
            .checked_add(interval_outputs)
            .ok_or(ResampleError::OutputCountOverflow)?;
        usize::try_from(total).map_err(|_| ResampleError::OutputCountOverflow)
    }

    /// Converts one consecutive mono input chunk into caller-owned output.
    ///
    /// Linear interpolation is used between source samples. The method first
    /// validates all input and output capacity, then updates phase and history.
    /// If it returns an error, the resampler state and output slice are
    /// unchanged.
    pub fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, ResampleError> {
        if self.finished {
            return Err(ResampleError::StreamFinished);
        }
        if let Some(index) = input.iter().position(|sample| !sample.is_finite()) {
            return Err(ResampleError::NonFiniteInput { index });
        }

        let required = self.required_output_samples(input.len())?;
        if output.len() < required {
            return Err(ResampleError::OutputBufferTooSmall {
                required,
                available: output.len(),
            });
        }
        if input.is_empty() {
            return Ok(0);
        }

        let input_step = u128::from(self.input_rate_hz);
        let output_scale = u128::from(self.output_rate_hz);
        let output_scale_f64 = f64::from(self.output_rate_hz);
        let mut phase = self.next_phase_numerator;
        let mut previous = self.previous_sample;
        let mut output_index = 0_usize;

        for &current in input {
            match previous {
                None => {
                    output[output_index] = current;
                    output_index += 1;
                    previous = Some(current);
                }
                Some(previous_value) => {
                    while phase <= output_scale {
                        let fraction = phase as f64 / output_scale_f64;
                        let left = f64::from(previous_value);
                        let right = f64::from(current);
                        output[output_index] = (left + (right - left) * fraction) as f32;
                        output_index += 1;
                        phase += input_step;
                    }

                    phase -= output_scale;
                    previous = Some(current);
                }
            }
        }

        self.next_phase_numerator = phase;
        self.previous_sample = previous;
        debug_assert_eq!(output_index, required);
        Ok(output_index)
    }

    /// Returns how many samples are needed to finish the current stream.
    ///
    /// The final source sample is held constant over the remaining interval.
    /// This produces a duration-correct tail without extrapolating a new slope
    /// beyond the last input sample.
    pub fn required_finish_samples(&self) -> Result<usize, ResampleError> {
        if self.finished || self.previous_sample.is_none() {
            return Ok(0);
        }

        let output_scale = u128::from(self.output_rate_hz);
        let phase = self.next_phase_numerator;
        let count = if phase >= output_scale {
            0
        } else {
            (output_scale - 1 - phase) / u128::from(self.input_rate_hz) + 1
        };
        usize::try_from(count).map_err(|_| ResampleError::OutputCountOverflow)
    }

    /// Finishes the stream by holding its last sample through the final interval.
    ///
    /// If output is too small, the method returns an error and leaves the
    /// stream unfinished so the caller can retry with a larger slice.
    /// Calling finish again after success is a harmless no-op.
    pub fn finish(&mut self, output: &mut [f32]) -> Result<usize, ResampleError> {
        if self.finished {
            return Ok(0);
        }

        let required = self.required_finish_samples()?;
        if output.len() < required {
            return Err(ResampleError::OutputBufferTooSmall {
                required,
                available: output.len(),
            });
        }

        if let Some(last_sample) = self.previous_sample {
            output[..required].fill(last_sample);
        }

        self.finished = true;
        Ok(required)
    }

    /// Resets history and phase for a new, independent stream.
    pub fn reset(&mut self) {
        self.next_phase_numerator = u128::from(self.input_rate_hz);
        self.previous_sample = None;
        self.finished = false;
    }
}
