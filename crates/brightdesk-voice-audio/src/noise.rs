//! Local, bounded microphone noise suppression for speech dictation.
//!
//! The Automatic mode uses the WebRTC noise estimator and a conservative 6 dB
//! suppression level. It runs on the recognition worker, never in the capture
//! callback, and accepts 10 ms mono f32 frames at 16 kHz. Input chunks may have
//! arbitrary boundaries; this adapter joins them into complete frames.
//!
//! This is a best-effort suppressor, not speaker separation. The estimator
//! adapts its noise estimate over time. It does not guarantee that every
//! transient, competing speaker, wind burst, or clipped signal can be removed.

use std::error::Error;
use std::fmt;

use sonora_ns::config::{NsConfig, SuppressionLevel, NS_FRAME_SIZE};
use sonora_ns::noise_suppressor::NoiseSuppressor;

/// Required mono f32 recognition rate for the current noise-suppression adapter.
pub const NOISE_SAMPLE_RATE_HZ: u32 = 16_000;

/// Number of samples in one 10 ms noise-suppression frame.
pub const NOISE_FRAME_SAMPLES: usize = NS_FRAME_SIZE;

/// Noise-processing policy for one dictation session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseProcessingMode {
    /// Do not modify the microphone input.
    Off,
    /// Use the local adaptive noise estimator with conservative suppression.
    ///
    /// This mode is available for 16 kHz mono f32 recognition input. Other
    /// recognition rates are passed through unchanged by the worker.
    Automatic,
}

/// A bounded local noise-processing error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseProcessingError {
    /// Automatic noise suppression currently supports 16 kHz mono f32 input.
    UnsupportedSampleRate {
        /// Sample rate requested by the recognizer.
        sample_rate_hz: u32,
    },
    /// The supplied output slice cannot hold all complete frames produced.
    OutputBufferTooSmall {
        /// Minimum required output length.
        required: usize,
        /// Actual available output length.
        available: usize,
    },
    /// Input contains a NaN or infinite sample.
    NonFiniteInput {
        /// Index of the invalid sample within the current input slice.
        index: usize,
    },
    /// The processor has already been finalized.
    StreamFinished,
}

impl fmt::Display for NoiseProcessingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "automatic noise suppression does not support {sample_rate_hz} Hz"
                )
            }
            Self::OutputBufferTooSmall {
                required,
                available,
            } => write!(
                f,
                "noise-processing output requires {required} samples, but {available} are available"
            ),
            Self::NonFiniteInput { index } => {
                write!(
                    f,
                    "noise-processing input contains a non-finite sample at index {index}"
                )
            }
            Self::StreamFinished => f.write_str("noise-processing stream is already finished"),
        }
    }
}

impl Error for NoiseProcessingError {}

/// One-session streaming processor that preserves arbitrary chunk boundaries.
///
/// Automatic mode buffers less than one 10 ms frame between calls. It returns
/// only complete processed frames from `process`; `finish` zero-pads and
/// processes the final partial frame, then returns only the original sample
/// count. This adds at most one frame of buffering and never changes duration.
pub struct NoiseProcessor {
    mode: NoiseProcessingMode,
    suppressor: Option<NoiseSuppressor>,
    frame: [f32; NOISE_FRAME_SAMPLES],
    frame_len: usize,
    finished: bool,
}

impl fmt::Debug for NoiseProcessor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NoiseProcessor")
            .field("mode", &self.mode)
            .field("frame_len", &self.frame_len)
            .field("finished", &self.finished)
            .finish_non_exhaustive()
    }
}

impl NoiseProcessor {
    /// Creates a local processor for one recognition stream.
    pub fn new(
        mode: NoiseProcessingMode,
        sample_rate_hz: u32,
    ) -> Result<Self, NoiseProcessingError> {
        let suppressor = match mode {
            NoiseProcessingMode::Off => None,
            NoiseProcessingMode::Automatic => {
                if sample_rate_hz != NOISE_SAMPLE_RATE_HZ {
                    return Err(NoiseProcessingError::UnsupportedSampleRate { sample_rate_hz });
                }
                Some(NoiseSuppressor::new(NsConfig {
                    target_level: SuppressionLevel::K6dB,
                }))
            }
        };

        Ok(Self {
            mode,
            suppressor,
            frame: [0.0; NOISE_FRAME_SAMPLES],
            frame_len: 0,
            finished: false,
        })
    }

    /// Returns the selected mode.
    pub const fn mode(&self) -> NoiseProcessingMode {
        self.mode
    }

    /// Processes an arbitrary-sized mono f32 chunk.
    ///
    /// The caller must provide enough output for all complete frames formed
    /// from this chunk plus the prior partial frame. On a capacity or input
    /// validation error, processor state and output are left unchanged.
    pub fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, NoiseProcessingError> {
        if self.finished {
            return Err(NoiseProcessingError::StreamFinished);
        }

        if let Some(index) = input.iter().position(|sample| !sample.is_finite()) {
            return Err(NoiseProcessingError::NonFiniteInput { index });
        }

        if self.mode == NoiseProcessingMode::Off {
            if output.len() < input.len() {
                return Err(NoiseProcessingError::OutputBufferTooSmall {
                    required: input.len(),
                    available: output.len(),
                });
            }
            output[..input.len()].copy_from_slice(input);
            return Ok(input.len());
        }

        let combined = self.frame_len.checked_add(input.len()).ok_or(
            NoiseProcessingError::OutputBufferTooSmall {
                required: usize::MAX,
                available: output.len(),
            },
        )?;
        let required = (combined / NOISE_FRAME_SAMPLES) * NOISE_FRAME_SAMPLES;
        if output.len() < required {
            return Err(NoiseProcessingError::OutputBufferTooSmall {
                required,
                available: output.len(),
            });
        }

        let mut input_index = 0;
        let mut output_index = 0;
        while input_index < input.len() {
            let frame_remaining = NOISE_FRAME_SAMPLES - self.frame_len;
            let input_remaining = input.len() - input_index;
            let copied = frame_remaining.min(input_remaining);
            self.frame[self.frame_len..self.frame_len + copied]
                .copy_from_slice(&input[input_index..input_index + copied]);
            self.frame_len += copied;
            input_index += copied;

            if self.frame_len == NOISE_FRAME_SAMPLES {
                self.process_complete_frame();
                output[output_index..output_index + NOISE_FRAME_SAMPLES]
                    .copy_from_slice(&self.frame);
                output_index += NOISE_FRAME_SAMPLES;
                self.frame.fill(0.0);
                self.frame_len = 0;
            }
        }

        Ok(output_index)
    }

    /// Flushes the last partial frame without extending the original stream.
    ///
    /// The unused portion is zero-filled only inside the local processor. The
    /// returned slice contains exactly the samples originally supplied.
    pub fn finish(&mut self, output: &mut [f32]) -> Result<usize, NoiseProcessingError> {
        if self.finished {
            return Ok(0);
        }
        if self.mode == NoiseProcessingMode::Off || self.frame_len == 0 {
            self.finished = true;
            return Ok(0);
        }
        if output.len() < self.frame_len {
            return Err(NoiseProcessingError::OutputBufferTooSmall {
                required: self.frame_len,
                available: output.len(),
            });
        }

        let valid_samples = self.frame_len;
        self.frame[valid_samples..].fill(0.0);
        self.process_complete_frame();
        output[..valid_samples].copy_from_slice(&self.frame[..valid_samples]);
        self.frame.fill(0.0);
        self.frame_len = 0;
        self.finished = true;
        Ok(valid_samples)
    }

    fn process_complete_frame(&mut self) {
        if let Some(suppressor) = self.suppressor.as_mut() {
            // Brightdesk's capture and recognizer contract uses normalised
            // floating-point PCM (-1.0..=1.0). WebRTC's low-level suppressor
            // uses FloatS16 units, so scale before analysis and restore after.
            for sample in &mut self.frame {
                *sample *= 32_768.0;
            }
            suppressor.analyze(&self.frame);
            suppressor.process(&mut self.frame);
            for sample in &mut self.frame {
                *sample /= 32_768.0;
            }
        }
    }
}
