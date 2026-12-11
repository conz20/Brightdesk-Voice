//! Worker-side bridge from the bounded microphone ring to local recognition.
//!
//! Call this type from a dedicated worker thread, never from an audio callback.
//! It drains a fixed-size number of mono samples, resamples into the exact
//! format requested by the recognizer, optionally applies bounded local noise
//! suppression, and passes borrowed chunks to the validated local-recognition
//! session. No audio or transcript is persisted.

use crate::buffer::MAX_CAPACITY_SAMPLES;
use crate::noise::{
    NoiseProcessingError, NoiseProcessingMode, NoiseProcessor, NOISE_FRAME_SAMPLES,
    NOISE_SAMPLE_RATE_HZ,
};
use crate::resample::{LinearResampler, ResampleError};
use crate::spsc::SpscConsumer;
use brightdesk_voice_core::{
    AudioChunk, AudioFormat, LocalRecognitionSession, LocalRecognizer, PcmSampleFormat, PcmSamples,
    RecognitionAudioQualityIssue, RecognitionError, RecognitionRequest,
    RecognitionSessionEvent, SegmentFinality, TranscriptSegment,
};
use std::error::Error;
use std::fmt;

/// Configuration, audio-processing, resampling, or local-recognizer failure from the worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecognitionWorkerError {
    /// The microphone's source sample rate must be non-zero.
    InvalidInputSampleRate,
    /// The worker's bounded input chunk size must be non-zero.
    InvalidChunkCapacity,
    /// The requested recognizer format must be mono f32 PCM.
    RecognitionFormatMustBeMonoF32,
    /// The preallocated output scratch buffer would exceed the audio limit.
    OutputCapacityTooLarge,
    /// A bounded worker scratch buffer could not be allocated.
    ScratchAllocationFailed,
    /// The worker was already finished or cancelled.
    SessionClosed,
    /// Streaming sample-rate conversion failed.
    Resample(ResampleError),
    /// Local noise processing failed.
    NoiseProcessing(NoiseProcessingError),
    /// The validated local recognizer rejected the audio or session operation.
    Recognition(RecognitionError),
}

impl fmt::Display for RecognitionWorkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInputSampleRate => {
                f.write_str("input sample rate must be greater than zero")
            }
            Self::InvalidChunkCapacity => {
                f.write_str("worker input chunk capacity must be greater than zero")
            }
            Self::RecognitionFormatMustBeMonoF32 => {
                f.write_str("the audio worker requires a mono f32 recognizer input format")
            }
            Self::OutputCapacityTooLarge => {
                f.write_str("worker output scratch capacity exceeds the audio sample limit")
            }
            Self::ScratchAllocationFailed => {
                f.write_str("could not allocate bounded worker audio scratch storage")
            }
            Self::SessionClosed => f.write_str("audio recognition worker is already closed"),
            Self::Resample(error) => write!(f, "audio resampling failed: {error}"),
            Self::NoiseProcessing(error) => write!(f, "local noise processing failed: {error}"),
            Self::Recognition(error) => write!(f, "local recognition failed: {error}"),
        }
    }
}

impl Error for RecognitionWorkerError {}

impl From<ResampleError> for RecognitionWorkerError {
    fn from(error: ResampleError) -> Self {
        Self::Resample(error)
    }
}

impl From<NoiseProcessingError> for RecognitionWorkerError {
    fn from(error: NoiseProcessingError) -> Self {
        Self::NoiseProcessing(error)
    }
}

impl From<RecognitionError> for RecognitionWorkerError {
    fn from(error: RecognitionError) -> Self {
        Self::Recognition(error)
    }
}

/// One bounded unit of worker activity. It contains counts, transcript output,
/// and content-free recognition-quality findings; it never exposes or retains
/// the captured PCM samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecognitionWorkerBatch {
    input_samples: usize,
    output_samples: usize,
    segments: Vec<TranscriptSegment>,
    session_event: Option<RecognitionSessionEvent>,
    audio_quality_issues: Vec<RecognitionAudioQualityIssue>,
}

impl RecognitionWorkerBatch {
    fn empty() -> Self {
        Self {
            input_samples: 0,
            output_samples: 0,
            segments: Vec::new(),
            session_event: None,
            audio_quality_issues: Vec::new(),
        }
    }

    /// Number of mono samples drained from the capture ring.
    pub const fn input_samples(&self) -> usize {
        self.input_samples
    }

    /// Number of mono samples passed to the recognizer after resampling and optional noise processing.
    pub const fn output_samples(&self) -> usize {
        self.output_samples
    }

    /// Transcript segments emitted for this batch, if any.
    pub fn segments(&self) -> &[TranscriptSegment] {
        &self.segments
    }

    /// Terminal recognition event reported while processing or polling.
    pub const fn session_event(&self) -> Option<RecognitionSessionEvent> {
        self.session_event
    }

    /// Current non-fatal audio-quality findings from the local recognizer.
    ///
    /// An empty slice means the provider currently reports no quality issue.
    /// These findings never end the session or imply a recognizer failure.
    pub fn audio_quality_issues(&self) -> &[RecognitionAudioQualityIssue] {
        &self.audio_quality_issues
    }

    /// Consumes the batch and returns its transcript segments.
    pub fn into_segments(self) -> Vec<TranscriptSegment> {
        self.segments
    }
}

/// Bounded worker-side audio bridge for one validated local recognizer session.
///
/// The capture callback owns the matching SPSC producer. This worker owns the
/// consumer and must be called from a separate worker thread. Stop microphone
/// capture before calling finish, so no more samples can be published while
/// the worker drains the remaining ring contents.
pub struct RecognitionWorker {
    consumer: SpscConsumer,
    resampler: LinearResampler,
    output_format: AudioFormat,
    input_scratch: Vec<f32>,
    output_scratch: Vec<f32>,
    processing_scratch: Vec<f32>,
    noise_processor: Option<NoiseProcessor>,
    session: Box<dyn LocalRecognitionSession>,
    session_event: Option<RecognitionSessionEvent>,
    closed: bool,
}

impl RecognitionWorker {
    /// Creates a worker and starts a capability-validated local recognizer
    /// session. All required bounded scratch buffers are allocated once before processing.
    ///
    /// The SPSC consumer supplies mono f32 samples at input_sample_rate_hz.
    /// The request must ask the recognizer for mono f32 PCM; the worker performs
    /// the required sample-rate conversion outside the microphone callback.
    pub fn new<R>(
        consumer: SpscConsumer,
        input_sample_rate_hz: u32,
        request: RecognitionRequest,
        recognizer: &R,
        max_input_chunk_samples: usize,
    ) -> Result<Self, RecognitionWorkerError>
    where
        R: LocalRecognizer + ?Sized,
    {
        Self::new_with_noise_processing_mode(
            consumer,
            input_sample_rate_hz,
            request,
            recognizer,
            max_input_chunk_samples,
            NoiseProcessingMode::Off,
        )
    }

    /// Creates a worker with an explicit local noise-processing policy.
    ///
    /// Automatic mode currently activates the WebRTC estimator only for 16 kHz
    /// mono f32 recognition input. It buffers less than one 10 ms frame between
    /// calls and runs outside the real-time capture callback. Unsupported
    /// recognition rates safely retain the original audio path.
    pub fn new_with_noise_processing_mode<R>(
        consumer: SpscConsumer,
        input_sample_rate_hz: u32,
        request: RecognitionRequest,
        recognizer: &R,
        max_input_chunk_samples: usize,
        noise_mode: NoiseProcessingMode,
    ) -> Result<Self, RecognitionWorkerError>
    where
        R: LocalRecognizer + ?Sized,
    {
        if input_sample_rate_hz == 0 {
            return Err(RecognitionWorkerError::InvalidInputSampleRate);
        }
        if max_input_chunk_samples == 0 || max_input_chunk_samples > MAX_CAPACITY_SAMPLES {
            return Err(RecognitionWorkerError::InvalidChunkCapacity);
        }

        let output_format = request.audio_format();
        if output_format.channel_count() != 1
            || output_format.sample_format() != PcmSampleFormat::F32
        {
            return Err(RecognitionWorkerError::RecognitionFormatMustBeMonoF32);
        }

        let output_capacity = maximum_output_capacity(
            max_input_chunk_samples,
            input_sample_rate_hz,
            output_format.sample_rate_hz(),
        )?;
        let resampler = LinearResampler::new(input_sample_rate_hz, output_format.sample_rate_hz())?;
        let input_scratch = allocate_scratch(max_input_chunk_samples)?;
        let output_scratch = allocate_scratch(output_capacity)?;
        let noise_processor = if noise_mode == NoiseProcessingMode::Automatic
            && output_format.sample_rate_hz() == NOISE_SAMPLE_RATE_HZ
        {
            Some(NoiseProcessor::new(noise_mode, output_format.sample_rate_hz())?)
        } else {
            None
        };
        let processing_scratch = if noise_processor.is_some() {
            let capacity = output_capacity
                .checked_add(NOISE_FRAME_SAMPLES - 1)
                .filter(|capacity| *capacity <= MAX_CAPACITY_SAMPLES)
                .ok_or(RecognitionWorkerError::OutputCapacityTooLarge)?;
            allocate_scratch(capacity)?
        } else {
            Vec::new()
        };

        // Start only after all local configuration and bounded allocations pass.
        let session = recognizer.start_session(request)?;

        Ok(Self {
            consumer,
            resampler,
            output_format,
            input_scratch,
            output_scratch,
            processing_scratch,
            noise_processor,
            session,
            session_event: None,
            closed: false,
        })
    }

    /// Drains and processes at most one bounded input chunk.
    ///
    /// An empty ring returns a zero-count batch without sending an empty audio
    /// chunk to the recognizer. Any processing/provider error cancels the
    /// session so already-consumed audio cannot be mistaken for a retryable
    /// operation.
    pub fn process_next(&mut self) -> Result<RecognitionWorkerBatch, RecognitionWorkerError> {
        if self.closed || self.session_event.is_some() {
            return Err(RecognitionWorkerError::SessionClosed);
        }

        let mut batch = match self.process_next_inner() {
            Ok(batch) => batch,
            Err(error) => {
                // Capture may still be running. Close the recognizer immediately,
                // but leave the queued ring drain to the owner after capture stops.
                self.cancel_session();
                return Err(error);
            }
        };

        match self.session.poll_event() {
            Ok(Some(event)) => {
                self.session_event = Some(event);
                batch.session_event = Some(event);
            }
            Ok(None) => {}
            Err(error) => {
                self.cancel_session();
                return Err(RecognitionWorkerError::Recognition(error));
            }
        }

        // A terminal session must not continue publishing quality hints after
        // its accepted transcript has been finalized.
        if self.session_event.is_none() {
            match self.session.current_audio_quality_issues() {
                Ok(issues) => batch.audio_quality_issues = issues,
                Err(error) => {
                    self.cancel_session();
                    return Err(RecognitionWorkerError::Recognition(error));
                }
            }
        }

        Ok(batch)
    }

    /// Returns whether this worker has an active local noise suppressor.
    pub const fn noise_processing_active(&self) -> bool {
        self.noise_processor.is_some()
    }

    fn process_next_inner(&mut self) -> Result<RecognitionWorkerBatch, RecognitionWorkerError> {
        let input_count = self.consumer.try_pop(&mut self.input_scratch);
        if input_count == 0 {
            return Ok(RecognitionWorkerBatch::empty());
        }

        let mut resampled_count = 0;
        let mut recognition_count = 0;
        let result = (|| -> Result<Vec<TranscriptSegment>, RecognitionWorkerError> {
            resampled_count = self
                .resampler
                .process(&self.input_scratch[..input_count], &mut self.output_scratch)?;

            let recognition_samples = if let Some(processor) = self.noise_processor.as_mut() {
                recognition_count = processor.process(
                    &self.output_scratch[..resampled_count],
                    &mut self.processing_scratch,
                )?;
                &self.processing_scratch[..recognition_count]
            } else {
                recognition_count = resampled_count;
                &self.output_scratch[..recognition_count]
            };

            if recognition_count == 0 {
                return Ok(Vec::new());
            }

            let chunk = AudioChunk::new(
                self.output_format,
                PcmSamples::F32(recognition_samples),
            )?;
            Ok(self.session.push_audio(chunk)?)
        })();

        // Audio is borrowed by the recognizer only for the duration of the
        // call. Clear consumed, resampled, and processed samples before polling.
        self.input_scratch[..input_count].fill(0.0);
        self.output_scratch[..resampled_count].fill(0.0);
        if !self.processing_scratch.is_empty() {
            self.processing_scratch[..recognition_count].fill(0.0);
        }

        let segments = result?;
        Ok(RecognitionWorkerBatch {
            input_samples: input_count,
            output_samples: recognition_count,
            segments,
            session_event: None,
            audio_quality_issues: Vec::new(),
        })
    }

    /// Drains all currently queued samples, flushes the resampler tail, and
    /// finalizes the local recognizer session.
    ///
    /// The caller must stop the capture stream first. Calling finish twice,
    /// or processing after finish, returns SessionClosed.
    pub fn finish(&mut self) -> Result<Vec<TranscriptSegment>, RecognitionWorkerError> {
        if self.closed {
            return Err(RecognitionWorkerError::SessionClosed);
        }

        let mut segments = Vec::new();
        if self.session_event == Some(RecognitionSessionEvent::AutomaticTimeout) {
            // The recognizer has declared the complete session terminal. Samples
            // queued after that event are not sent into the completed session.
            self.discard_pending_audio();
        } else {
            loop {
                let batch = match self.process_next() {
                    Ok(batch) => batch,
                    Err(error) => {
                        // finish requires capture to be stopped, so it is safe to
                        // discard any samples that remain after a worker failure.
                        self.cancel();
                        return Err(error);
                    }
                };
                let terminal_event = batch.session_event().is_some();
                let input_samples = batch.input_samples();
                segments.extend(batch.into_segments());
                if input_samples == 0 || terminal_event {
                    break;
                }
            }
        }

        if self.session_event == Some(RecognitionSessionEvent::AutomaticTimeout) {
            self.discard_pending_audio();
        }

        let mut tail_count = 0;
        let mut processed_tail_count = 0;
        let mut processor_flush_count = 0;
        let finish_result = (|| {
            if self.session_event == Some(RecognitionSessionEvent::AutomaticTimeout) {
                return Ok(());
            }
            let tail_capacity = self.resampler.required_finish_samples()?;
            if tail_capacity > self.output_scratch.len() {
                return Err(RecognitionWorkerError::OutputCapacityTooLarge);
            }
            tail_count = self.resampler.finish(&mut self.output_scratch)?;

            if let Some(processor) = self.noise_processor.as_mut() {
                processed_tail_count = processor.process(
                    &self.output_scratch[..tail_count],
                    &mut self.processing_scratch,
                )?;
                if processed_tail_count > 0 {
                    let chunk = AudioChunk::new(
                        self.output_format,
                        PcmSamples::F32(&self.processing_scratch[..processed_tail_count]),
                    )?;
                    segments.extend(self.session.push_audio(chunk)?);
                }
                processor_flush_count = processor.finish(
                    &mut self.processing_scratch[processed_tail_count..],
                )?;
                if processor_flush_count > 0 {
                    let start = processed_tail_count;
                    let end = start + processor_flush_count;
                    let chunk = AudioChunk::new(
                        self.output_format,
                        PcmSamples::F32(&self.processing_scratch[start..end]),
                    )?;
                    segments.extend(self.session.push_audio(chunk)?);
                }
            } else if tail_count > 0 {
                let chunk = AudioChunk::new(
                    self.output_format,
                    PcmSamples::F32(&self.output_scratch[..tail_count]),
                )?;
                segments.extend(self.session.push_audio(chunk)?);
            }
            Ok(())
        })();

        self.output_scratch[..tail_count].fill(0.0);
        self.processing_scratch[..processed_tail_count + processor_flush_count].fill(0.0);
        if let Err(error) = finish_result {
            self.cancel();
            return Err(error);
        }

        // Release temporary audio before finalising the provider session.
        self.clear_audio_scratch();

        // Mark closed before invoking provider finalisation.
        self.closed = true;
        match self.session.finish() {
            Ok(final_segments) => {
                if self.session_event == Some(RecognitionSessionEvent::AutomaticTimeout) {
                    segments.retain(|segment| segment.finality() == SegmentFinality::Final);
                    segments.extend(
                        final_segments
                            .into_iter()
                            .filter(|segment| segment.finality() == SegmentFinality::Final),
                    );
                } else {
                    segments.extend(final_segments);
                }
                Ok(segments)
            }
            Err(error) => Err(RecognitionWorkerError::Recognition(error)),
        }
    }

    fn clear_audio_scratch(&mut self) {
        self.input_scratch.fill(0.0);
        self.output_scratch.fill(0.0);
        self.processing_scratch.fill(0.0);
        // Drop the one-session processor state, including its adaptive noise estimate.
        self.noise_processor = None;
        // The resampler retains its previous sample and anti-alias filter
        // history between blocks. Reset it on terminal cleanup as well.
        self.resampler.reset();
    }

    /// Cancels the recognizer and makes the worker terminal.
    ///
    /// Stop or cancel the microphone capture session before calling this
    /// method. Once the producer can no longer publish samples, the worker
    /// drains and clears every queued ring slot as well as its scratch buffers.
    pub fn cancel(&mut self) {
        self.cancel_session();
        self.discard_pending_audio();
    }

    fn cancel_session(&mut self) {
        self.clear_audio_scratch();
        if !self.closed {
            self.closed = true;
            self.session.cancel();
        }
    }

    fn discard_pending_audio(&mut self) {
        loop {
            let count = self.consumer.try_pop(&mut self.input_scratch);
            if count == 0 {
                break;
            }
            self.input_scratch[..count].fill(0.0);
        }
        self.clear_audio_scratch();
    }

    /// Returns a best-effort, content-free snapshot of the capture ring.
    pub fn queued_input_samples(&self) -> usize {
        self.consumer.stats().queued_samples
    }

    /// Returns whether this worker has finished or been cancelled.
    pub const fn is_closed(&self) -> bool {
        self.closed
    }
}

impl Drop for RecognitionWorker {
    fn drop(&mut self) {
        // Drop must remain bounded even if the capture producer is still live.
        // The owner is responsible for stopping capture; an explicit cancel
        // after that stop drains and clears any remaining ring samples.
        self.cancel_session();
    }
}

fn allocate_scratch(capacity: usize) -> Result<Vec<f32>, RecognitionWorkerError> {
    let mut samples = Vec::new();
    samples
        .try_reserve_exact(capacity)
        .map_err(|_| RecognitionWorkerError::ScratchAllocationFailed)?;
    samples.resize(capacity, 0.0);
    Ok(samples)
}

fn maximum_output_capacity(
    input_samples: usize,
    input_rate_hz: u32,
    output_rate_hz: u32,
) -> Result<usize, RecognitionWorkerError> {
    let input_samples = u128::try_from(input_samples)
        .map_err(|_| RecognitionWorkerError::OutputCapacityTooLarge)?;
    let scaled = input_samples
        .checked_mul(u128::from(output_rate_hz))
        .ok_or(RecognitionWorkerError::OutputCapacityTooLarge)?;
    let rounded = scaled
        .checked_add(u128::from(input_rate_hz) - 1)
        .ok_or(RecognitionWorkerError::OutputCapacityTooLarge)?
        / u128::from(input_rate_hz);
    let capacity = rounded
        .checked_add(2)
        .ok_or(RecognitionWorkerError::OutputCapacityTooLarge)?;
    let capacity =
        usize::try_from(capacity).map_err(|_| RecognitionWorkerError::OutputCapacityTooLarge)?;

    if capacity > MAX_CAPACITY_SAMPLES {
        return Err(RecognitionWorkerError::OutputCapacityTooLarge);
    }
    Ok(capacity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spsc::SpscSampleBuffer;
    use brightdesk_voice_core::{
        testing::NoopRecognizer, Confidence, LanguageSelection, LanguageTag, RecognitionMode,
        RecognitionRequest, RecognizerCapabilities,
    };

    fn recognizer() -> NoopRecognizer {
        NoopRecognizer::new(
            RecognizerCapabilities::new(
                "brightdesk.worker-scratch-test",
                "test-only",
                vec![LanguageTag::parse("en-AU").unwrap()],
                vec![RecognitionMode::Streaming],
                vec![PcmSampleFormat::F32],
                vec![16_000],
                vec![1],
                false,
                false,
                true,
            )
            .unwrap(),
        )
    }

    fn request() -> RecognitionRequest {
        RecognitionRequest::new(
            AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
            RecognitionMode::Streaming,
            LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
            Confidence::ZERO,
            false,
        )
    }

    #[test]
    fn process_next_clears_audio_scratch_after_recognizer_handoff() {
        let recognizer = recognizer();
        let (mut producer, consumer) = SpscSampleBuffer::new(32).unwrap().split();
        producer.try_push(&[0.25; 8]).unwrap();

        let mut worker =
            RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 8).unwrap();
        let batch = worker.process_next().unwrap();

        assert_eq!(batch.input_samples(), 8);
        assert!(worker.input_scratch.iter().all(|sample| *sample == 0.0));
        assert!(worker.output_scratch.iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn cancel_clears_audio_scratch_and_cancels_once() {
        let recognizer = recognizer();
        let (mut producer, consumer) = SpscSampleBuffer::new(32).unwrap().split();
        producer.try_push(&[0.5; 8]).unwrap();

        let mut worker =
            RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 8).unwrap();
        assert_eq!(worker.queued_input_samples(), 8);
        worker.cancel();

        assert_eq!(worker.queued_input_samples(), 0);
        assert!(worker.input_scratch.iter().all(|sample| *sample == 0.0));
        assert!(worker.output_scratch.iter().all(|sample| *sample == 0.0));
        drop(worker);
        assert_eq!(recognizer.stats().sessions_cancelled(), 1);
    }

    #[test]
    fn finish_clears_resampler_tail_scratch() {
        let recognizer = recognizer();
        let (mut producer, consumer) = SpscSampleBuffer::new(32).unwrap().split();
        // Six samples at 44.1 kHz leave a one-sample resampler tail at 16 kHz.
        producer.try_push(&[0.25; 6]).unwrap();

        let mut worker =
            RecognitionWorker::new(consumer, 44_100, request(), &recognizer, 8).unwrap();
        worker.finish().unwrap();

        assert_eq!(recognizer.stats().frames_received(), 3);
        assert!(worker.input_scratch.iter().all(|sample| *sample == 0.0));
        assert!(worker.output_scratch.iter().all(|sample| *sample == 0.0));
        assert!(worker.is_closed());
    }

    #[test]
    fn refuses_resampler_output_that_would_exceed_the_chunk_limit() {
        let recognizer = recognizer();
        let (_producer, consumer) = SpscSampleBuffer::new(8).unwrap().split();
        let large_format = AudioFormat::new(1_000_000, 1, PcmSampleFormat::F32).unwrap();
        let request = RecognitionRequest::new(
            large_format,
            RecognitionMode::Streaming,
            LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
            Confidence::ZERO,
            false,
        );

        assert!(matches!(
            RecognitionWorker::new(consumer, 1, request, &recognizer, 2),
            Err(RecognitionWorkerError::OutputCapacityTooLarge)
        ));
        assert_eq!(recognizer.stats().sessions_started(), 0);
    }

    #[test]
    fn rejects_non_mono_or_non_f32_output_before_starting_session() {
        let recognizer = recognizer();
        let (_producer, consumer) = SpscSampleBuffer::new(8).unwrap().split();
        let stereo_format = AudioFormat::new(16_000, 2, PcmSampleFormat::F32).unwrap();
        let stereo_request = RecognitionRequest::new(
            stereo_format,
            RecognitionMode::Streaming,
            LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
            Confidence::ZERO,
            false,
        );

        assert!(matches!(
            RecognitionWorker::new(consumer, 48_000, stereo_request, &recognizer, 8),
            Err(RecognitionWorkerError::RecognitionFormatMustBeMonoF32)
        ));
        assert_eq!(recognizer.stats().sessions_started(), 0);
    }

    #[test]
    fn cancel_resets_resampler_sample_and_filter_history() {
        let recognizer = recognizer();
        let (mut producer, consumer) = SpscSampleBuffer::new(32).unwrap().split();
        producer.try_push(&[0.25; 8]).unwrap();

        let mut worker =
            RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 8).unwrap();
        worker.process_next().unwrap();
        assert!(!worker.resampler.has_reset_state());

        worker.cancel();

        assert!(worker.resampler.has_reset_state());
    }

    #[test]
    fn finish_resets_resampler_sample_and_filter_history() {
        let recognizer = recognizer();
        let (mut producer, consumer) = SpscSampleBuffer::new(32).unwrap().split();
        producer.try_push(&[0.25; 8]).unwrap();

        let mut worker =
            RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 8).unwrap();
        worker.finish().unwrap();

        assert!(worker.resampler.has_reset_state());
    }
}
