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
use crate::noise::NoiseProcessingMode;
use crate::worker::{RecognitionWorker, RecognitionWorkerBatch, RecognitionWorkerError};
use brightdesk_voice_core::{
    dictation_button::{DictationButtonAction, DictationButtonState},
    LocalRecognizer, RecognitionRequest, RecognitionSessionEvent, SegmentFinality,
    TranscriptSegment,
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

/// Final transcript data and capture diagnostics observed while finalizing.
///
/// CaptureSession releases its backend stream even when pause reports an
/// error. The worker can therefore safely drain and finish; both the stop
/// operation error and the original fatal capture reason are retained for
/// host-side diagnostics and policy. They must not automatically become a
/// modal customer-facing error when the session has stopped safely. Accepted
/// transcript text remains available either way.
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

/// One microphone capture session joined to one capability-validated local recognizer.
///
/// The backend stream is constructed paused. Call start to begin capture, then
/// call process_next from a dedicated worker thread while capture is active.
/// finish stops/releases capture before draining and finalizing recognition.
/// cancel stops capture before clearing queued audio and cancelling recognition.
pub struct DictationSession<S: CaptureStreamControl> {
    capture: CaptureSession<S>,
    worker: RecognitionWorker,
    button_state: DictationButtonState,
    automatic_finalization: Option<DictationFinalization>,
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
        Self::open_with_noise_processing_mode(
            backend,
            config,
            ring_capacity_samples,
            request,
            recognizer,
            max_input_chunk_samples,
            NoiseProcessingMode::Automatic,
        )
    }

    /// Opens a session with an explicit local noise-processing policy.
    ///
    /// Automatic is the normal Dictation default. It uses the local adaptive
    /// WebRTC noise estimator for 16 kHz recognition input. Unsupported
    /// recognition sample rates safely use the unprocessed audio path.
    pub fn open_with_noise_processing_mode<B, R>(
        backend: &B,
        config: CaptureConfig,
        ring_capacity_samples: usize,
        request: RecognitionRequest,
        recognizer: &R,
        max_input_chunk_samples: usize,
        noise_mode: NoiseProcessingMode,
    ) -> Result<Self, DictationSessionError>
    where
        B: CaptureBackend<Stream = S>,
        R: LocalRecognizer + ?Sized,
    {
        let (capture, consumer) = CaptureSession::open(backend, config, ring_capacity_samples)?;
        let worker = RecognitionWorker::new_with_noise_processing_mode(
            consumer,
            config.sample_rate_hz,
            request,
            recognizer,
            max_input_chunk_samples,
            noise_mode,
        )?;

        Ok(Self {
            capture,
            worker,
            button_state: DictationButtonState::Off,
            automatic_finalization: None,
        })
    }

    /// Starts microphone capture after both capture and recognizer are prepared.
    ///
    /// A product may call this after a Start action returned by
    /// click_dictation_button(). Direct callers are also supported: an Off
    /// button is moved through Starting automatically before capture begins.
    pub fn start(&mut self) -> Result<(), DictationSessionError> {
        let state = self.capture.health().state();
        if state != CaptureState::Prepared {
            if state == CaptureState::Failed {
                // A prior fatal callback may leave a stream handle retained.
                // Release it before clearing the worker's bounded audio ring.
                self.capture.cancel();
                self.worker.cancel();
                self.button_state.on_terminal();
            }
            return Err(DictationSessionError::CaptureControl(
                CaptureControlError::InvalidState(state),
            ));
        }

        if self.button_state == DictationButtonState::Off {
            let _ = self.button_state.click();
        }
        if self.button_state != DictationButtonState::Starting {
            return Err(DictationSessionError::CaptureControl(
                CaptureControlError::InvalidState(state),
            ));
        }

        if let Err(error) = self.capture.start() {
            // CaptureSession drops its stream when play fails. Explicitly close
            // both sides so a prepared recognizer and queued audio are released.
            self.capture.cancel();
            self.worker.cancel();
            self.button_state.on_terminal();
            return Err(DictationSessionError::CaptureControl(error));
        }
        let _ = self.button_state.on_started();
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
            self.button_state.on_terminal();
            return Err(DictationSessionError::NotCapturing(state));
        }
        if !matches!(state, CaptureState::Running | CaptureState::RunningDegraded) {
            return Err(DictationSessionError::NotCapturing(state));
        }

        let batch = match self.worker.process_next() {
            Ok(batch) => batch,
            Err(error) => {
                // Close capture before clearing the remaining ring. A live
                // producer must never race an unbounded cancellation drain.
                self.capture.cancel();
                self.worker.cancel();
                self.button_state.on_terminal();
                return Err(DictationSessionError::Worker(error));
            }
        };

        if batch.session_event() == Some(RecognitionSessionEvent::AutomaticTimeout) {
            // The local recognizer has ended the complete continuous session.
            // Stop the microphone before the worker drains/discards any later
            // queued audio and asks the recognizer for accepted final segments.
            let capture_stop_error = self.capture.stop().err();
            let capture_failure_error = self.capture.health().failure_error();
            let segments = match self.worker.finish() {
                Ok(segments) => segments
                    .into_iter()
                    .filter(|segment| segment.finality() == SegmentFinality::Final)
                    .collect(),
                Err(error) => {
                    self.button_state.on_terminal();
                    return Err(DictationSessionError::Worker(error));
                }
            };
            self.button_state.on_terminal();
            self.automatic_finalization = Some(DictationFinalization {
                segments,
                capture_stop_error,
                capture_failure_error,
            });
        }

        Ok(batch)
    }

    /// Stops/releases capture, drains the ring and finalizes local recognition.
    ///
    /// Any stream pause error is returned inside DictationFinalization while
    /// the already-captured transcript remains available. A repeated finish
    /// after cancellation or completion returns the existing terminal state.
    pub fn finish(&mut self) -> Result<DictationFinalization, DictationSessionError> {
        let state = self.capture.health().state();
        if matches!(
            state,
            CaptureState::Prepared | CaptureState::Stopped | CaptureState::Cancelled
        ) || self.worker.is_closed()
        {
            self.button_state.on_terminal();
            return Err(DictationSessionError::NotCapturing(state));
        }

        // Direct finish callers and callers driven by the button's Stop action
        // share the same transition. The active session can only move from
        // Listening to Stopping once; repeated button clicks are handled as
        // NoOp by DictationButtonState.
        if self.button_state == DictationButtonState::Listening {
            let _ = self.button_state.click();
        }
        if self.button_state != DictationButtonState::Stopping {
            self.button_state.on_terminal();
            return Err(DictationSessionError::NotCapturing(state));
        }

        let capture_stop_error = self.capture.stop().err();
        let capture_failure_error = self.capture.health().failure_error();
        let segments = match self.worker.finish() {
            Ok(segments) => segments,
            Err(error) => {
                self.button_state.on_terminal();
                return Err(DictationSessionError::Worker(error));
            }
        };
        if !self.button_state.on_stopped() {
            self.button_state.on_terminal();
        }
        Ok(DictationFinalization {
            segments,
            capture_stop_error,
            capture_failure_error,
        })
    }

    /// Takes the final transcript produced by recognizer-reported automatic
    /// timeout completion. This returns `Some` only once.
    ///
    /// Products should call this after `process_next` returns a batch whose
    /// session_event is `AutomaticTimeout`. The same Dictation button is
    /// already Off and the microphone has been released.
    pub fn take_automatic_finalization(&mut self) -> Option<DictationFinalization> {
        self.automatic_finalization.take()
    }

    /// Stops/releases capture before clearing queued audio and cancelling recognition.
    ///
    /// This is also the reset path for a product losing its valid insertion
    /// target, so the shared Dictation button cannot remain ON.
    pub fn cancel(&mut self) {
        self.capture.cancel();
        self.worker.cancel();
        self.automatic_finalization = None;
        self.button_state.on_terminal();
    }

    /// Handles a click on the one customer-facing Dictation button.
    ///
    /// Call this from the product-owned mouse click handler. Start means
    /// call start(); Stop means call finish(); NoOp means a transition is
    /// already pending or this session is terminal.
    pub fn click_dictation_button(&mut self) -> DictationButtonAction {
        if matches!(
            self.capture.health().state(),
            CaptureState::Stopped | CaptureState::Cancelled | CaptureState::Failed
        ) {
            self.button_state.on_terminal();
            return DictationButtonAction::NoOp;
        }
        self.button_state.click()
    }

    /// Returns the shared Dictation button state for the product UI.
    ///
    /// A fatal backend callback changes capture health immediately. Reflect
    /// that terminal state as Off even before the worker next processes it.
    pub fn dictation_button_state(&self) -> DictationButtonState {
        if matches!(
            self.capture.health().state(),
            CaptureState::Stopped | CaptureState::Cancelled | CaptureState::Failed
        ) {
            DictationButtonState::Off
        } else {
            self.button_state
        }
    }

    /// Returns the capture lifecycle state.
    pub fn capture_state(&self) -> CaptureState {
        self.capture.health().state()
    }

    /// Returns whether the local noise suppressor is active for this session.
    ///
    /// This is false when processing is explicitly Off or when the recognizer
    /// sample rate is not currently supported by the suppressor.
    pub const fn noise_processing_active(&self) -> bool {
        self.worker.noise_processing_active()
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
        self.button_state.on_terminal();
    }
}
