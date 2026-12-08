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
            Self::OutputBufferTooSmall {
                required,
                available,
            } => write!(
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

const BUTTERWORTH_8_Q: [f64; 4] = [
    0.509_795_579_104_159_2,
    0.601_344_886_935_045_3,
    0.899_976_223_136_415_8,
    2.562_915_447_741_506_4,
];

/// One second-order section in the streaming anti-alias filter.
#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadLowPass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadLowPass {
    fn new(sample_rate_hz: u32, cutoff_hz: f64, q: f64) -> Self {
        let omega = 2.0 * std::f64::consts::PI * cutoff_hz / f64::from(sample_rate_hz);
        let sine = omega.sin();
        let cosine = omega.cos();
        let alpha = sine / (2.0 * q);
        let a0 = 1.0 + alpha;

        Self {
            b0: (1.0 - cosine) * 0.5 / a0,
            b1: (1.0 - cosine) / a0,
            b2: (1.0 - cosine) * 0.5 / a0,
            a1: (-2.0 * cosine) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn prime(&mut self, constant_sample: f64) {
        self.z1 = (1.0 - self.b0) * constant_sample;
        self.z2 = (self.b2 - self.a2) * constant_sample;
    }

    fn process(&mut self, sample: f64) -> f64 {
        let output = self.b0 * sample + self.z1;
        self.z1 = self.b1 * sample - self.a1 * output + self.z2;
        self.z2 = self.b2 * sample - self.a2 * output;
        output
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Streaming, allocation-free linear resampler for mono f32 PCM.
///
/// Downsampling also applies an eighth-order Butterworth low-pass filter before
/// interpolation, using four fixed biquad sections and caller-independent
/// state. Equal-rate conversion and upsampling do not apply this filter.
///
/// Input chunks must be consecutive parts of the same mono stream. The phase
/// accumulator is integer-based, so fractional ratios do not accumulate
/// floating-point timing drift. process is all-or-nothing with respect to
/// output capacity: on an error, no samples, filter state, or phase are consumed.
///
/// The final interval is held at the last sample by finish, completing the
/// requested stream duration without extrapolating a new waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearResampler {
    input_rate_hz: u32,
    output_rate_hz: u32,
    next_phase_numerator: u128,
    previous_sample: Option<f32>,
    anti_alias_filter: Option<[BiquadLowPass; 4]>,
    finished: bool,
}

impl LinearResampler {
    /// Creates a mono resampler for the supplied input and output rates.
    pub fn new(input_rate_hz: u32, output_rate_hz: u32) -> Result<Self, ResampleError> {
        if input_rate_hz == 0 || output_rate_hz == 0 {
            return Err(ResampleError::InvalidSampleRate);
        }

        let anti_alias_filter = if output_rate_hz < input_rate_hz {
            let cutoff_hz = f64::from(output_rate_hz) * 0.45;
            Some(std::array::from_fn(|index| {
                BiquadLowPass::new(input_rate_hz, cutoff_hz, BUTTERWORTH_8_Q[index])
            }))
        } else {
            None
        };

        Ok(Self {
            input_rate_hz,
            output_rate_hz,
            next_phase_numerator: u128::from(input_rate_hz),
            previous_sample: None,
            anti_alias_filter,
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
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) -> Result<usize, ResampleError> {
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
        let mut anti_alias_filter = self.anti_alias_filter;
        let mut output_index = 0_usize;

        for &input_sample in input {
            let current = match anti_alias_filter.as_mut() {
                Some(stages) => {
                    if previous.is_none() {
                        for stage in stages.iter_mut() {
                            stage.prime(f64::from(input_sample));
                        }
                    }
                    stages
                        .iter_mut()
                        .fold(f64::from(input_sample), |sample, stage| {
                            stage.process(sample)
                        }) as f32
                }
                None => input_sample,
            };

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
        self.anti_alias_filter = anti_alias_filter;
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
        if let Some(stages) = self.anti_alias_filter.as_mut() {
            for stage in stages {
                stage.reset();
            }
        }
        self.finished = false;
    }

    #[cfg(test)]
    pub(crate) fn has_reset_state(&self) -> bool {
        self.next_phase_numerator == u128::from(self.input_rate_hz)
            && self.previous_sample.is_none()
            && !self.finished
            && self
                .anti_alias_filter
                .as_ref()
                .map(|stages| {
                    stages
                        .iter()
                        .all(|stage| stage.z1 == 0.0 && stage.z2 == 0.0)
                })
                .unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_clears_sample_and_filter_history_and_restores_phase() {
        let mut resampler = LinearResampler::new(48_000, 16_000).unwrap();
        let mut warmup_output = [0.0; 32];
        let warmup_count = resampler.process(&[0.75; 48], &mut warmup_output).unwrap();
        assert!(warmup_count > 0);
        assert!(!resampler.has_reset_state());

        let mut finish_output = [0.0; 32];
        resampler.finish(&mut finish_output).unwrap();
        assert!(!resampler.has_reset_state());

        resampler.reset();
        assert!(resampler.has_reset_state());

        let input = [0.25; 48];
        let mut actual = [0.0; 32];
        let mut expected = [0.0; 32];
        let actual_count = resampler.process(&input, &mut actual).unwrap();

        let mut fresh = LinearResampler::new(48_000, 16_000).unwrap();
        let expected_count = fresh.process(&input, &mut expected).unwrap();

        assert_eq!(actual_count, expected_count);
        assert_eq!(&actual[..actual_count], &expected[..expected_count]);
    }
}
