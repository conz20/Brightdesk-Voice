//! High-level owner for one local dictation capture and recognition session.
//!
//! This type keeps capture and recognition shutdown in the correct order:
//! stop or cancel the microphone first, then finish/cancel the worker. It does
//! not create threads or open platform devices itself; the supplied backend
//! owns device access and the caller schedules process_next on a worker thread.

use crate::capture::{
    CaptureBackend, CaptureConfig, CaptureControlError, CaptureHealth, CaptureOpenError,
    CaptureSession, CaptureState, CaptureStreamControl, CaptureStreamError,
};
use crate::worker::{RecognitionWorker, RecognitionWorkerBatch, RecognitionWorkerError};
use brightdesk_voice_core::{
    dictation_button::{DictationButtonAction, DictationButtonState},
    LocalRecognizer, RecognitionRequest, TranscriptSegment,
};
use std::error::Error;
use std::fmt;

/// Failure while opening, starting, or processing a dictation session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictationSessionError {
    /// Capture stream construction failed.
    CaptureOpen(CaptureOpenError),
    /// Starting or stopping the capture stream failed.
    CaptureControl(CaptureControlError),
    /// The recognition worker failed.
    Worker(RecognitionWorkerError),
    /// Audio processing was requested while capture was not active.
    NotCapturing(CaptureState),
}

impl fmt::Display for DictationSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CaptureOpen(error) => write!(f, "unable to open dictation capture: {error}"),
            Self::CaptureControl(error) => write!(f, "dictation capture control failed: {error}"),
            Self::Worker(error) => write!(f, "dictation recognition worker failed: {error}"),
            Self::NotCapturing(state) => {
                write!(
                    f,
                    "dictation audio cannot be processed while capture is {state:?}"
                )
            }
        }
    }
}

impl Error for DictationSessionError {}

impl From<CaptureOpenError> for DictationSessionError {
    fn from(error: CaptureOpenError) -> Self {
        Self::CaptureOpen(error)
    }
}

impl From<RecognitionWorkerError> for DictationSessionError {
    fn from(error: RecognitionWorkerError) -> Self {
        Self::Worker(error)
    }
}

/// Final transcript data and capture errors observed while finalizing.
///
/// CaptureSession releases its backend stream even when pause reports an
/// error. The worker can therefore safely drain and finish; both the stop
/// operation error and the original fatal capture reason are retained here so
/// the product can report them without discarding the transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictationFinalization {
    segments: Vec<TranscriptSegment>,
    capture_stop_error: Option<CaptureControlError>,
    capture_failure_error: Option<CaptureStreamError>,
}

impl DictationFinalization {
    /// Transcript segments emitted during the final drain and model finish.
    pub fn segments(&self) -> &[TranscriptSegment] {
        &self.segments
    }

    /// Capture pause error, if one occurred while its stream was being released.
    pub const fn capture_stop_error(&self) -> Option<CaptureControlError> {
        self.capture_stop_error
    }

    /// Original fatal microphone or backend error, if capture failed.
    ///
    /// This remains separate from the stop-operation error, which may describe
    /// a later pause notification.
    pub const fn capture_failure_error(&self) -> Option<CaptureStreamError> {
        self.capture_failure_error
    }

    /// Consumes the finalization and returns its transcript segments.
    pub fn into_segments(self) -> Vec<TranscriptSegment> {
        self.segments
    }
}

/// Outcome of activating the one product-facing Dictation button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DictationButtonResult {
    /// Capture successfully started and the button is now Listening.
    Started,
    /// Capture stopped and local recognition returned its final transcript.
    Stopped(DictationFinalization),
    /// Activation arrived during a pending start/stop transition.
    NoOp,
}

/// One microphone capture session joined to one capability-validated local recognizer.
///
/// The session owns the shared button state as well as capture and recognition
/// lifecycle. Product hosts should call `activate_button` for the same Dictation
/// control on start and stop; direct `start`/`finish` methods remain for internal
/// lifecycle tests and lower-level orchestration.
pub struct DictationSession<S: CaptureStreamControl> {
    capture: CaptureSession<S>,
    worker: RecognitionWorker,
    button: DictationButtonState,
}

impl<S: CaptureStreamControl> DictationSession<S> {
    /// Opens capture and creates the validated local recognition worker.
    ///
    /// The worker's source sample rate comes from the selected device
    /// configuration. The capture callback writes only to the bounded producer;
    /// recognition and resampling run when process_next is invoked by the
    /// caller on its worker thread.
    pub fn open<B, R>(
        backend: &B,
        config: CaptureConfig,
        ring_capacity_samples: usize,
        request: RecognitionRequest,
        recognizer: &R,
        max_input_chunk_samples: usize,
    ) -> Result<Self, DictationSessionError>
    where
        B: CaptureBackend<Stream = S>,
        R: LocalRecognizer + ?Sized,
    {
        let (capture, consumer) = CaptureSession::open(backend, config, ring_capacity_samples)?;
        let worker = RecognitionWorker::new(
            consumer,
            config.sample_rate_hz,
            request,
            recognizer,
            max_input_chunk_samples,
        )?;

        Ok(Self {
            capture,
            worker,
            button: DictationButtonState::Off,
        })
    }

    /// Activates the one customer-facing Dictation button.
    ///
    /// The button starts on the first activation and stops on the next. A
    /// successful start is reported only after the capture backend confirms
    /// that the stream is playing. During a pending transition, an additional
    /// activation is ignored.
    pub fn activate_button(&mut self) -> Result<DictationButtonResult, DictationSessionError> {
        match self.button.click() {
            DictationButtonAction::Start => {
                self.start_after_button_click()?;
                Ok(DictationButtonResult::Started)
            }
            DictationButtonAction::Stop => self
                .finish_after_button_click()
                .map(DictationButtonResult::Stopped),
            DictationButtonAction::NoOp => Ok(DictationButtonResult::NoOp),
        }
    }

    /// Starts microphone capture after both capture and recognizer are prepared.
    ///
    /// This lower-level method uses the same state model as `activate_button`.
    pub fn start(&mut self) -> Result<(), DictationSessionError> {
        let state = self.capture.health().state();
        if self.button != DictationButtonState::Off {
            return Err(DictationSessionError::CaptureControl(
                CaptureControlError::InvalidState(state),
            ));
        }
        match self.button.click() {
            DictationButtonAction::Start => self.start_after_button_click(),
            DictationButtonAction::Stop | DictationButtonAction::NoOp => Err(
                DictationSessionError::CaptureControl(CaptureControlError::InvalidState(state)),
            ),
        }
    }

    fn start_after_button_click(&mut self) -> Result<(), DictationSessionError> {
        let state = self.capture.health().state();
        if state != CaptureState::Prepared {
            if state == CaptureState::Failed {
                // A prior fatal callback may leave a stream handle retained.
                // Release it before clearing the worker's bounded audio ring.
                self.capture.cancel();
                self.worker.cancel();
            }
            self.button.on_terminal();
            return Err(DictationSessionError::CaptureControl(
                CaptureControlError::InvalidState(state),
            ));
        }

        if let Err(error) = self.capture.start() {
            // CaptureSession drops its stream when play fails. Explicitly close
            // both sides so a prepared recognizer and queued audio are released.
            self.capture.cancel();
            self.worker.cancel();
            self.button.on_terminal();
            return Err(DictationSessionError::CaptureControl(error));
        }

        // The control must not report Listening until the stream is confirmed.
        if !self.button.on_started() {
            self.capture.cancel();
            self.worker.cancel();
            self.button.on_terminal();
            return Err(DictationSessionError::CaptureControl(
                CaptureControlError::InvalidState(self.capture.health().state()),
            ));
        }
        Ok(())
    }

    /// Processes one bounded audio block while capture is active.
    pub fn process_next(&mut self) -> Result<RecognitionWorkerBatch, DictationSessionError> {
        let state = self.capture.health().state();
        if state == CaptureState::Failed {
            // A fatal device/backend error means the capture owner must release
            // the stream before the worker drains and clears any queued samples.
            self.capture.cancel();
            self.worker.cancel();
            self.button.on_terminal();
            return Err(DictationSessionError::NotCapturing(state));
        }
        if !matches!(state, CaptureState::Running | CaptureState::RunningDegraded) {
            return Err(DictationSessionError::NotCapturing(state));
        }

        match self.worker.process_next() {
            Ok(batch) => Ok(batch),
            Err(error) => {
                // Close capture before clearing the remaining ring. A live
                // producer must never race an unbounded cancellation drain.
                self.capture.cancel();
                self.worker.cancel();
                self.button.on_terminal();
                Err(DictationSessionError::Worker(error))
            }
        }
    }

    /// Stops/releases capture, drains the ring and finalizes local recognition.
    ///
    /// Any stream pause error is returned inside DictationFinalization while
    /// the already-captured transcript remains available. A repeated finish
    /// after cancellation or completion returns the existing terminal state.
    pub fn finish(&mut self) -> Result<DictationFinalization, DictationSessionError> {
        let state = self.capture.health().state();
        if self.button != DictationButtonState::Listening {
            return Err(DictationSessionError::NotCapturing(state));
        }
        if self.button.click() != DictationButtonAction::Stop {
            return Err(DictationSessionError::NotCapturing(state));
        }
        self.finish_after_button_click()
    }

    fn finish_after_button_click(
        &mut self,
    ) -> Result<DictationFinalization, DictationSessionError> {
        let state = self.capture.health().state();
        if matches!(
            state,
            CaptureState::Prepared | CaptureState::Stopped | CaptureState::Cancelled
        ) || self.worker.is_closed()
        {
            self.button.on_terminal();
            return Err(DictationSessionError::NotCapturing(state));
        }

        let capture_stop_error = self.capture.stop().err();
        let capture_failure_error = self.capture.health().failure_error();
        let segments = match self.worker.finish() {
            Ok(segments) => segments,
            Err(error) => {
                self.button.on_terminal();
                return Err(DictationSessionError::Worker(error));
            }
        };
        if !self.button.on_stopped() {
            self.button.on_terminal();
        }
        Ok(DictationFinalization {
            segments,
            capture_stop_error,
            capture_failure_error,
        })
    }

    /// Stops/releases capture before clearing queued audio and cancelling recognition.
    pub fn cancel(&mut self) {
        self.capture.cancel();
        self.worker.cancel();
        self.button.on_terminal();
    }

    /// Returns the current state of the single Dictation button.
    pub const fn button_state(&self) -> DictationButtonState {
        self.button
    }

    /// Returns the capture lifecycle state.
    pub fn capture_state(&self) -> CaptureState {
        self.capture.health().state()
    }

    /// Returns the number of mono samples currently queued for the worker.
    pub fn queued_input_samples(&self) -> usize {
        self.worker.queued_input_samples()
    }

    /// Returns whether the recognition worker has finished or been cancelled.
    pub fn worker_is_closed(&self) -> bool {
        self.worker.is_closed()
    }

    /// Returns the content-free capture health handle.
    pub fn capture_health(&self) -> &CaptureHealth {
        self.capture.health()
    }
}

impl<S: CaptureStreamControl> Drop for DictationSession<S> {
    fn drop(&mut self) {
        // Release the capture producer before asking the worker to wipe the
        // ring, then cancel the local model session. This preserves the SPSC
        // ownership and ensures pending microphone samples are discarded.
        self.capture.cancel();
        self.worker.cancel();
    }
}
