//! Provider-neutral microphone capture lifecycle and callback ingestion.
//!
//! This module deliberately has no platform-audio dependency. A CPAL adapter
//! implements CaptureBackend and CaptureStreamControl, while the callback
//! forwards borrowed interleaved PCM into the SPSC producer. Recognition,
//! resampling, and other expensive work remain outside the audio callback.

use crate::buffer::BufferConfigError;
use crate::spsc::{SpscConsumer, SpscProducer, SpscSampleBuffer, SpscWriteError};
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// Input sample representation accepted by the first capture adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSampleFormat {
    /// Normalized floating-point PCM.
    F32,
    /// Signed 16-bit integer PCM.
    I16,
}

/// Actual microphone input format selected from the device's supported list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureConfig {
    /// Input sample rate reported by the selected device, in hertz.
    pub sample_rate_hz: u32,
    /// Number of interleaved input channels.
    pub channel_count: u16,
    /// Native input sample representation.
    pub sample_format: InputSampleFormat,
}

impl CaptureConfig {
    fn is_valid(self) -> bool {
        self.sample_rate_hz > 0 && self.channel_count > 0
    }
}

/// Lifecycle state exposed to the product UI and capture worker.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureState {
    /// Stream has been built but play has not been requested.
    Prepared = 0,
    /// Audio stream is actively capturing.
    Running = 1,
    /// Capture continues, but the backend reported a non-fatal route change,
    /// scheduling change, or audio dropout that the product should surface.
    RunningDegraded = 2,
    /// Capture was stopped normally and the stream handle released.
    Stopped = 3,
    /// Capture was explicitly cancelled or the owning session was dropped.
    Cancelled = 4,
    /// A fatal stream or backend error occurred.
    Failed = 5,
}

impl CaptureState {
    fn from_code(value: u8) -> Self {
        match value {
            0 => Self::Prepared,
            1 => Self::Running,
            2 => Self::RunningDegraded,
            3 => Self::Stopped,
            4 => Self::Cancelled,
            _ => Self::Failed,
        }
    }
}

/// Content-free audio-backend errors normalized for the product layer.
///
/// This mirrors the meaningful distinctions needed from CPAL 0.18.2 while
/// keeping the audio core independent of that crate. New backend errors must
/// be mapped explicitly or to Other; callback code must not log audio data.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureStreamError {
    /// The selected audio host or service is unavailable.
    HostUnavailable = 1,
    /// The selected microphone was removed or is no longer available.
    DeviceNotAvailable = 2,
    /// The operating system denied microphone or device access.
    PermissionDenied = 3,
    /// Another application or stream currently holds the device.
    DeviceBusy = 4,
    /// The device cannot provide the requested stream configuration.
    UnsupportedConfiguration = 5,
    /// The backend does not implement the requested input operation.
    UnsupportedOperation = 6,
    /// The active stream configuration was invalidated and must be rebuilt.
    StreamInvalidated = 7,
    /// The operating system could not allocate a required audio resource.
    ResourceExhausted = 8,
    /// The default audio route changed; some backends continue capturing.
    DeviceChanged = 9,
    /// The backend refused real-time scheduling; capture may continue degraded.
    RealtimeDenied = 10,
    /// The backend returned an unclassified error.
    BackendFailure = 11,
    /// A future or otherwise unclassified error.
    Other = 12,
    /// The audio backend reported an input/output discontinuity (dropout).
    Xrun = 13,
    /// The backend rejected an invalid stream argument or input parameter.
    InvalidInput = 14,
}

impl CaptureStreamError {
    /// Converts a stable numeric code back into a capture error.
    ///
    /// This is primarily useful to keep callback error storage atomic and
    /// content-free. Zero and unknown values do not represent an error.
    pub const fn from_code(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::HostUnavailable),
            2 => Some(Self::DeviceNotAvailable),
            3 => Some(Self::PermissionDenied),
            4 => Some(Self::DeviceBusy),
            5 => Some(Self::UnsupportedConfiguration),
            6 => Some(Self::UnsupportedOperation),
            7 => Some(Self::StreamInvalidated),
            8 => Some(Self::ResourceExhausted),
            9 => Some(Self::DeviceChanged),
            10 => Some(Self::RealtimeDenied),
            11 => Some(Self::BackendFailure),
            12 => Some(Self::Other),
            13 => Some(Self::Xrun),
            14 => Some(Self::InvalidInput),
            _ => None,
        }
    }

    const fn is_non_fatal(self) -> bool {
        matches!(
            self,
            Self::DeviceChanged | Self::RealtimeDenied | Self::Xrun
        )
    }
}

impl fmt::Display for CaptureStreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::HostUnavailable => "audio host is unavailable",
            Self::DeviceNotAvailable => "selected audio device is unavailable",
            Self::PermissionDenied => "microphone permission was denied",
            Self::DeviceBusy => "audio device is busy",
            Self::UnsupportedConfiguration => "audio configuration is unsupported",
            Self::UnsupportedOperation => "audio input operation is unsupported",
            Self::StreamInvalidated => "audio stream configuration was invalidated",
            Self::ResourceExhausted => "audio resources are exhausted",
            Self::DeviceChanged => "the default audio route changed",
            Self::RealtimeDenied => "real-time scheduling was denied",
            Self::BackendFailure => "audio backend failed",
            Self::Other => "audio backend returned an unknown error",
            Self::Xrun => "audio stream reported an audio dropout",
            Self::InvalidInput => "audio backend rejected an invalid input parameter",
        })
    }
}

impl Error for CaptureStreamError {}

/// Operations supported by an opened, initially paused audio input stream.
///
/// CPAL 0.18.2's stream implementation supplies these operations through
/// StreamTrait. Keeping the trait local allows the capture lifecycle to be
/// tested without opening physical audio devices.
pub trait CaptureStreamControl: Send {
    /// Starts the stream. A backend must not start capture during construction.
    fn play(&self) -> Result<(), CaptureStreamError>;

    /// Pauses the stream before its handle is released.
    fn pause(&self) -> Result<(), CaptureStreamError>;
}

/// Shared, content-free state written by a backend stream-error callback.
#[derive(Debug)]
pub struct CaptureHealth {
    // State, last error, and first failure reason share one atomic snapshot.
    // This makes every diagnostic update linearizable without a spin lock,
    // including when a CPAL sample callback fails concurrently with a backend
    // error callback or a user-requested terminal transition.
    diagnostics: AtomicU32,
    // Counts sample callbacks that have claimed permission to write into the
    // ring. Shutdown closes the state first, then waits for this count to drain.
    active_callbacks: AtomicUsize,
    dropped_samples: AtomicU64,
    xrun_count: AtomicU64,
}

impl CaptureHealth {
    fn new() -> Self {
        Self {
            diagnostics: AtomicU32::new(Self::pack_diagnostics(
                CaptureState::Prepared,
                None,
                None,
            )),
            active_callbacks: AtomicUsize::new(0),
            dropped_samples: AtomicU64::new(0),
            xrun_count: AtomicU64::new(0),
        }
    }

    const STATE_MASK: u32 = 0b111;
    const ERROR_MASK: u32 = 0b1111;
    const LAST_ERROR_SHIFT: u32 = 3;
    const FAILURE_ERROR_SHIFT: u32 = 7;

    fn pack_diagnostics(
        state: CaptureState,
        last_error: Option<CaptureStreamError>,
        failure_error: Option<CaptureStreamError>,
    ) -> u32 {
        let last_error = last_error.map_or(0, |error| error as u32);
        let failure_error = failure_error.map_or(0, |error| error as u32);
        (state as u32)
            | (last_error << Self::LAST_ERROR_SHIFT)
            | (failure_error << Self::FAILURE_ERROR_SHIFT)
    }

    fn state_from_snapshot(snapshot: u32) -> CaptureState {
        CaptureState::from_code((snapshot & Self::STATE_MASK) as u8)
    }

    fn error_from_snapshot(snapshot: u32, shift: u32) -> Option<CaptureStreamError> {
        let code = ((snapshot >> shift) & Self::ERROR_MASK) as u8;
        CaptureStreamError::from_code(code)
    }

    fn with_state(snapshot: u32, state: CaptureState) -> u32 {
        (snapshot & !Self::STATE_MASK) | state as u32
    }

    fn with_error(
        snapshot: u32,
        shift: u32,
        error: CaptureStreamError,
    ) -> u32 {
        let mask = Self::ERROR_MASK << shift;
        (snapshot & !mask) | ((error as u32) << shift)
    }

    fn with_first_failure_error(
        snapshot: u32,
        error: CaptureStreamError,
    ) -> u32 {
        if Self::error_from_snapshot(snapshot, Self::FAILURE_ERROR_SHIFT).is_some() {
            snapshot
        } else {
            Self::with_error(snapshot, Self::FAILURE_ERROR_SHIFT, error)
        }
    }

    /// Returns the latest lifecycle state.
    pub fn state(&self) -> CaptureState {
        Self::state_from_snapshot(self.diagnostics.load(Ordering::SeqCst))
    }

    /// Returns the last normalized backend or callback error, if one occurred.
    pub fn last_error(&self) -> Option<CaptureStreamError> {
        Self::error_from_snapshot(
            self.diagnostics.load(Ordering::SeqCst),
            Self::LAST_ERROR_SHIFT,
        )
    }

    /// Returns the first error that caused this capture session to fail.
    ///
    /// The failure reason and Failed state are published in the same atomic
    /// update, so readers never observe a failed session without its reason.
    pub fn failure_error(&self) -> Option<CaptureStreamError> {
        let snapshot = self.diagnostics.load(Ordering::SeqCst);
        if Self::state_from_snapshot(snapshot) != CaptureState::Failed {
            return None;
        }
        Self::error_from_snapshot(snapshot, Self::FAILURE_ERROR_SHIFT)
    }

    /// Returns the number of mono samples rejected because the SPSC ring was full.
    pub fn dropped_samples(&self) -> u64 {
        self.dropped_samples.load(Ordering::Relaxed)
    }

    /// Returns the number of non-fatal audio discontinuity/dropout notifications.
    ///
    /// This counter contains no audio and saturates rather than wrapping.
    pub fn xrun_count(&self) -> u64 {
        self.xrun_count.load(Ordering::Relaxed)
    }

    /// Marks malformed callback PCM as a fatal input error.
    ///
    /// State and error diagnostics are changed with one lock-free compare-
    /// exchange. This path is safe to call from the audio sample callback.
    pub(crate) fn report_callback_input_error(&self) {
        loop {
            let snapshot = self.diagnostics.load(Ordering::SeqCst);
            let state = Self::state_from_snapshot(snapshot);
            if !matches!(
                state,
                CaptureState::Prepared | CaptureState::Running | CaptureState::RunningDegraded
            ) {
                return;
            }

            let updated = Self::with_error(
                Self::with_error(
                    Self::with_state(snapshot, CaptureState::Failed),
                    Self::LAST_ERROR_SHIFT,
                    CaptureStreamError::InvalidInput,
                ),
                Self::FAILURE_ERROR_SHIFT,
                CaptureStreamError::InvalidInput,
            );
            if self
                .diagnostics
                .compare_exchange_weak(
                    snapshot,
                    updated,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                )
                .is_ok()
            {
                return;
            }
        }
    }

    /// Records a stream error without retaining platform text or audio content.
    ///
    /// DeviceChanged, RealtimeDenied, and Xrun are non-fatal notifications:
    /// capture remains active but becomes visibly degraded. Each Xrun is also
    /// counted without retaining audio. State and diagnostics share one atomic
    /// snapshot, so a racing callback or terminal transition cannot overwrite
    /// the error belonging to the winning state transition.
    pub fn report_stream_error(&self, error: CaptureStreamError) {
        loop {
            let snapshot = self.diagnostics.load(Ordering::SeqCst);
            let current = Self::state_from_snapshot(snapshot);
            if matches!(
                current,
                CaptureState::Stopped | CaptureState::Cancelled | CaptureState::Failed
            ) {
                return;
            }

            let next = match (current, error.is_non_fatal()) {
                (CaptureState::Running, true) | (CaptureState::RunningDegraded, true) => {
                    CaptureState::RunningDegraded
                }
                (
                    CaptureState::Prepared | CaptureState::Running | CaptureState::RunningDegraded,
                    false,
                ) => CaptureState::Failed,
                _ => current,
            };

            let mut updated = Self::with_state(snapshot, next);
            updated = Self::with_error(updated, Self::LAST_ERROR_SHIFT, error);
            if next == CaptureState::Failed {
                updated = Self::with_first_failure_error(updated, error);
            }

            if self
                .diagnostics
                .compare_exchange_weak(
                    snapshot,
                    updated,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                )
                .is_ok()
            {
                if error == CaptureStreamError::Xrun {
                    let mut current = self.xrun_count.load(Ordering::Relaxed);
                    loop {
                        let next = current.saturating_add(1);
                        match self.xrun_count.compare_exchange_weak(
                            current,
                            next,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        ) {
                            Ok(_) => break,
                            Err(observed) => current = observed,
                        }
                    }
                }
                return;
            }
        }
    }

    fn record_dropped_samples(&self, count: usize) {
        let count = count as u64;
        let mut current = self.dropped_samples.load(Ordering::Relaxed);
        loop {
            let next = current.saturating_add(count);
            match self.dropped_samples.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(observed) => current = observed,
            }
        }
    }

    fn transition(&self, expected: CaptureState, next: CaptureState) -> Result<(), CaptureState> {
        loop {
            let snapshot = self.diagnostics.load(Ordering::SeqCst);
            let current = Self::state_from_snapshot(snapshot);
            if current != expected {
                return Err(current);
            }
            let updated = Self::with_state(snapshot, next);
            if self
                .diagnostics
                .compare_exchange_weak(
                    snapshot,
                    updated,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                )
                .is_ok()
            {
                return Ok(());
            }
        }
    }

    fn transition_active_to(
        &self,
        next: CaptureState,
        failure_error: Option<CaptureStreamError>,
    ) {
        loop {
            let snapshot = self.diagnostics.load(Ordering::SeqCst);
            let current = Self::state_from_snapshot(snapshot);
            if !matches!(
                current,
                CaptureState::Prepared | CaptureState::Running | CaptureState::RunningDegraded
            ) {
                return;
            }

            let mut updated = Self::with_state(snapshot, next);
            if let Some(error) = failure_error {
                updated = Self::with_first_failure_error(updated, error);
            }
            if self
                .diagnostics
                .compare_exchange_weak(
                    snapshot,
                    updated,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                )
                .is_ok()
            {
                return;
            }
        }
    }

    fn set_stopped_if_active(&self) {
        self.transition_active_to(CaptureState::Stopped, None);
    }

    fn set_failed_if_active(&self, error: CaptureStreamError) {
        self.transition_active_to(CaptureState::Failed, Some(error));
    }

    fn set_cancelled_if_active(&self) {
        self.transition_active_to(CaptureState::Cancelled, None);
    }

    /// Claims a lease for one sample callback's bounded ring-ingest operation.
    ///
    /// The increment and state check are sequentially consistent with the
    /// terminal transition and shutdown wait. A callback that observes an
    /// active state is therefore visible to the subsequent drain.
    fn begin_callback(&self) -> Result<CaptureCallbackGuard<'_>, CaptureState> {
        self.active_callbacks.fetch_add(1, Ordering::SeqCst);
        let state = self.state();
        if matches!(state, CaptureState::Running | CaptureState::RunningDegraded) {
            Ok(CaptureCallbackGuard { health: self })
        } else {
            self.active_callbacks.fetch_sub(1, Ordering::SeqCst);
            Err(state)
        }
    }

    /// Waits for callbacks that entered before the terminal state to release their
    /// ring-ingest leases.
    ///
    /// Call only from a control/worker thread, never from the audio callback.
    fn wait_for_callbacks(&self) {
        while self.active_callbacks.load(Ordering::SeqCst) != 0 {
            std::thread::yield_now();
        }
    }
}

/// RAII lease held while one callback may publish a PCM block to the SPSC ring.
struct CaptureCallbackGuard<'a> {
    health: &'a CaptureHealth,
}

impl Drop for CaptureCallbackGuard<'_> {
    fn drop(&mut self) {
        let previous = self.health.active_callbacks.fetch_sub(1, Ordering::SeqCst);
        debug_assert!(previous > 0, "capture callback lease underflow");
    }
}

/// Platform-specific input-stream construction boundary.
///
/// A CPAL 0.18.2 implementation owns the selected Device and uses its
/// build_input_stream API to move the producer and health handle into callbacks.
pub trait CaptureBackend {
    /// Concrete stream handle retained for the duration of the capture session.
    type Stream: CaptureStreamControl;

    /// Builds a paused stream and transfers ownership of the unique producer
    /// endpoint into its audio callback.
    fn build_input_stream(
        &self,
        config: CaptureConfig,
        producer: SpscProducer,
        health: Arc<CaptureHealth>,
    ) -> Result<Self::Stream, CaptureStreamError>;
}

/// Failure while validating or opening a capture stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureOpenError {
    /// Sample rate or channel count was zero.
    InvalidConfiguration,
    /// The SPSC ring capacity was invalid.
    Buffer(BufferConfigError),
    /// The platform backend could not construct the stream.
    Backend(CaptureStreamError),
}

impl fmt::Display for CaptureOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration => {
                f.write_str("capture sample rate and channel count must be greater than zero")
            }
            Self::Buffer(error) => write!(f, "invalid capture buffer: {error}"),
            Self::Backend(error) => write!(f, "unable to open microphone stream: {error}"),
        }
    }
}

impl Error for CaptureOpenError {}

/// Failure while starting or stopping an opened capture session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureControlError {
    /// The requested operation is invalid in the current state.
    InvalidState(CaptureState),
    /// The platform stream operation failed.
    Stream(CaptureStreamError),
}

impl fmt::Display for CaptureControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidState(state) => {
                write!(f, "capture operation is invalid while session is {state:?}")
            }
            Self::Stream(error) => write!(f, "capture stream operation failed: {error}"),
        }
    }
}

impl Error for CaptureControlError {}

/// Rejection of one callback's PCM input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureIngestError {
    /// The entire callback block did not fit in the ring.
    Full {
        /// Requested mono sample count.
        requested: usize,
        /// Free mono sample slots.
        available: usize,
    },
    /// A callback arrived while capture was not actively accepting audio.
    NotRunning(CaptureState),
    /// Interleaved audio declared zero channels.
    InvalidChannelCount,
    /// The callback ended before a complete channel frame.
    IncompleteFrame {
        /// Number of source samples supplied.
        sample_count: usize,
        /// Number of channels in one frame.
        channel_count: usize,
    },
    /// A floating-point callback contained NaN or infinity.
    NonFiniteSample {
        /// Index of the invalid source sample.
        index: usize,
    },
}

impl fmt::Display for CaptureIngestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full {
                requested,
                available,
            } => write!(
                f,
                "capture ring is full: requested {requested} samples, {available} available"
            ),
            Self::NotRunning(state) => {
                write!(f, "capture callback arrived while session was {state:?}")
            }
            Self::InvalidChannelCount => f.write_str("capture callback declared zero channels"),
            Self::IncompleteFrame {
                sample_count,
                channel_count,
            } => write!(
                f,
                "capture callback supplied {sample_count} samples for {channel_count} channels"
            ),
            Self::NonFiniteSample { index } => {
                write!(f, "capture callback sample {index} is not finite")
            }
        }
    }
}

impl Error for CaptureIngestError {}

impl From<SpscWriteError> for CaptureIngestError {
    fn from(error: SpscWriteError) -> Self {
        match error {
            SpscWriteError::Full {
                requested,
                available,
            } => Self::Full {
                requested,
                available,
            },
            SpscWriteError::InvalidChannelCount => Self::InvalidChannelCount,
            SpscWriteError::IncompleteFrame {
                sample_count,
                channel_count,
            } => Self::IncompleteFrame {
                sample_count,
                channel_count,
            },
            SpscWriteError::NonFiniteSample { index } => Self::NonFiniteSample { index },
        }
    }
}

/// An opened microphone session with explicit start, stop, and cancel behavior.
///
/// The stream is built paused. The caller must invoke start before audio
/// callbacks are expected. The session owns the stream handle; dropping the
/// session releases it. The returned consumer endpoint belongs to one worker.
pub struct CaptureSession<S: CaptureStreamControl> {
    stream: Option<S>,
    health: Arc<CaptureHealth>,
}

impl<S: CaptureStreamControl> CaptureSession<S> {
    /// Opens a backend stream and returns the session plus its unique worker endpoint.
    pub fn open<B>(
        backend: &B,
        config: CaptureConfig,
        ring_capacity_samples: usize,
    ) -> Result<(Self, SpscConsumer), CaptureOpenError>
    where
        B: CaptureBackend<Stream = S>,
    {
        if !config.is_valid() {
            return Err(CaptureOpenError::InvalidConfiguration);
        }

        let buffer =
            SpscSampleBuffer::new(ring_capacity_samples).map_err(CaptureOpenError::Buffer)?;
        let (producer, consumer) = buffer.split();
        let health = Arc::new(CaptureHealth::new());
        let stream = backend
            .build_input_stream(config, producer, Arc::clone(&health))
            .map_err(CaptureOpenError::Backend)?;

        Ok((
            CaptureSession {
                stream: Some(stream),
                health,
            },
            consumer,
        ))
    }

    /// Starts microphone capture. Calling start more than once is rejected.
    pub fn start(&mut self) -> Result<(), CaptureControlError> {
        self.health
            .transition(CaptureState::Prepared, CaptureState::Running)
            .map_err(CaptureControlError::InvalidState)?;

        let stream = self
            .stream
            .as_ref()
            .ok_or(CaptureControlError::InvalidState(self.health.state()))?;

        if let Err(error) = stream.play() {
            // A failed play operation means there is no active stream to
            // degrade. Preserve callback error details/counters, then make
            // the failed start terminal even for normally non-fatal notices.
            self.health.report_stream_error(error);
            self.health.set_failed_if_active(error);
            self.health.wait_for_callbacks();
            self.stream.take();
            let failure = self
                .health
                .failure_error()
                .or_else(|| self.health.last_error())
                .unwrap_or(error);
            return Err(CaptureControlError::Stream(failure));
        }

        let state = self.health.state();
        if state == CaptureState::Failed {
            self.health.wait_for_callbacks();
            self.stream.take();
            return Err(CaptureControlError::Stream(
                self.health
                    .failure_error()
                    .or_else(|| self.health.last_error())
                    .unwrap_or(CaptureStreamError::Other),
            ));
        }

        Ok(())
    }

    /// Stops capture, pauses the backend stream, waits for in-flight ring-ingest
    /// operations, and releases its handle.
    ///
    /// Once this returns, no callback that entered before the stop transition
    /// can still be publishing samples to the ring. Repeated stop calls are harmless.
    /// Stopping a failed stream preserves the original failure state.
    pub fn stop(&mut self) -> Result<(), CaptureControlError> {
        match self.health.state() {
            CaptureState::Stopped | CaptureState::Cancelled => return Ok(()),
            CaptureState::Failed => {
                self.health.wait_for_callbacks();
                self.stream.take();
                return Ok(());
            }
            CaptureState::Prepared => {
                // Publish the terminal state before releasing the backend.
                // A late error callback during stream destruction must not
                // turn a user-requested stop into a failed session.
                self.health.set_stopped_if_active();
                self.health.wait_for_callbacks();
                self.stream.take();
                return Ok(());
            }
            CaptureState::Running | CaptureState::RunningDegraded => {}
        }

        if let Some(stream) = self.stream.as_ref() {
            if let Err(error) = stream.pause() {
                self.health.report_stream_error(error);
                self.health.set_stopped_if_active();
                self.health.wait_for_callbacks();
                self.stream.take();
                // A callback may already have failed capture with a more
                // important reason than this later pause error. Keep that
                // original reason for the caller while last_error retains the
                // most recent backend notification.
                let failure = self.health.failure_error().unwrap_or(error);
                return Err(CaptureControlError::Stream(failure));
            }
        }

        // Close the state transition before dropping the stream: a backend
        // may still deliver a final callback while its handle is destroyed.
        self.health.set_stopped_if_active();
        self.health.wait_for_callbacks();
        self.stream.take();
        Ok(())
    }

    /// Cancels capture, waits for in-flight ring-ingest operations, and releases
    /// the stream without waiting for the recognition worker.
    ///
    /// Repeated cancellation is harmless. A prior Failed or Stopped result is
    /// preserved so the original outcome remains visible to the product.
    pub fn cancel(&mut self) {
        // Mark cancellation first so late callbacks cannot replace the
        // terminal user-requested outcome with a backend failure.
        self.health.set_cancelled_if_active();
        self.health.wait_for_callbacks();
        self.stream.take();
    }

    /// Returns the shared content-free capture health state.
    pub fn health(&self) -> &CaptureHealth {
        &self.health
    }
}

impl<S: CaptureStreamControl> Drop for CaptureSession<S> {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Pushes one interleaved i16 callback block into the SPSC ring as mono f32.
pub fn ingest_interleaved_i16(
    producer: &mut SpscProducer,
    health: &CaptureHealth,
    samples: &[i16],
    channel_count: usize,
) -> Result<(), CaptureIngestError> {
    let _callback = health
        .begin_callback()
        .map_err(CaptureIngestError::NotRunning)?;

    match producer.try_push_interleaved_i16_mono(samples, channel_count) {
        Ok(()) => Ok(()),
        Err(SpscWriteError::Full {
            requested,
            available,
        }) => {
            health.record_dropped_samples(requested);
            Err(CaptureIngestError::Full {
                requested,
                available,
            })
        }
        Err(error) => Err(CaptureIngestError::from(error)),
    }
}

/// Pushes one interleaved f32 callback block into the SPSC ring as mono f32.
pub fn ingest_interleaved_f32(
    producer: &mut SpscProducer,
    health: &CaptureHealth,
    samples: &[f32],
    channel_count: usize,
) -> Result<(), CaptureIngestError> {
    let _callback = health
        .begin_callback()
        .map_err(CaptureIngestError::NotRunning)?;

    match producer.try_push_interleaved_f32_mono(samples, channel_count) {
        Ok(()) => Ok(()),
        Err(SpscWriteError::Full {
            requested,
            available,
        }) => {
            health.record_dropped_samples(requested);
            Err(CaptureIngestError::Full {
                requested,
                available,
            })
        }
        Err(error) => Err(CaptureIngestError::from(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spsc::SpscProducer;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, TryRecvError},
        Arc, Barrier, Mutex,
    };
    use std::time::{Duration, Instant};

    struct CallbackDrainStream {
        pause_called: Arc<AtomicBool>,
        dropped: Arc<AtomicBool>,
        pause_error: Option<CaptureStreamError>,
    }

    impl CaptureStreamControl for CallbackDrainStream {
        fn play(&self) -> Result<(), CaptureStreamError> {
            Ok(())
        }

        fn pause(&self) -> Result<(), CaptureStreamError> {
            self.pause_called.store(true, Ordering::SeqCst);
            self.pause_error.map_or(Ok(()), Err)
        }
    }

    impl Drop for CallbackDrainStream {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    struct CallbackDrainBackend {
        health: Mutex<Option<Arc<CaptureHealth>>>,
        _producer: Mutex<Option<SpscProducer>>,
        pause_called: Arc<AtomicBool>,
        stream_dropped: Arc<AtomicBool>,
        pause_error: Option<CaptureStreamError>,
    }

    impl CallbackDrainBackend {
        fn new() -> Self {
            Self::with_pause_error(None)
        }

        fn with_pause_error(pause_error: Option<CaptureStreamError>) -> Self {
            Self {
                health: Mutex::new(None),
                _producer: Mutex::new(None),
                pause_called: Arc::new(AtomicBool::new(false)),
                stream_dropped: Arc::new(AtomicBool::new(false)),
                pause_error,
            }
        }
    }

    impl CaptureBackend for CallbackDrainBackend {
        type Stream = CallbackDrainStream;

        fn build_input_stream(
            &self,
            _config: CaptureConfig,
            producer: SpscProducer,
            health: Arc<CaptureHealth>,
        ) -> Result<Self::Stream, CaptureStreamError> {
            *self.health.lock().unwrap() = Some(health);
            *self._producer.lock().unwrap() = Some(producer);
            Ok(CallbackDrainStream {
                pause_called: Arc::clone(&self.pause_called),
                dropped: Arc::clone(&self.stream_dropped),
                pause_error: self.pause_error,
            })
        }
    }

    fn running_health() -> CaptureHealth {
        let health = CaptureHealth::new();
        health
            .transition(CaptureState::Prepared, CaptureState::Running)
            .unwrap();
        health
    }

    #[test]
    fn packed_diagnostics_round_trip_every_capture_error_code() {
        let errors = [
            CaptureStreamError::HostUnavailable,
            CaptureStreamError::DeviceNotAvailable,
            CaptureStreamError::PermissionDenied,
            CaptureStreamError::DeviceBusy,
            CaptureStreamError::UnsupportedConfiguration,
            CaptureStreamError::UnsupportedOperation,
            CaptureStreamError::StreamInvalidated,
            CaptureStreamError::ResourceExhausted,
            CaptureStreamError::DeviceChanged,
            CaptureStreamError::RealtimeDenied,
            CaptureStreamError::BackendFailure,
            CaptureStreamError::Other,
            CaptureStreamError::Xrun,
            CaptureStreamError::InvalidInput,
        ];

        for error in errors {
            let snapshot = CaptureHealth::pack_diagnostics(
                CaptureState::Failed,
                Some(error),
                Some(error),
            );

            assert_eq!(
                CaptureHealth::state_from_snapshot(snapshot),
                CaptureState::Failed
            );
            assert_eq!(
                CaptureHealth::error_from_snapshot(snapshot, CaptureHealth::LAST_ERROR_SHIFT),
                Some(error)
            );
            assert_eq!(
                CaptureHealth::error_from_snapshot(
                    snapshot,
                    CaptureHealth::FAILURE_ERROR_SHIFT
                ),
                Some(error)
            );
        }

        assert_eq!(
            CaptureStreamError::from_code(CaptureHealth::ERROR_MASK as u8 + 1),
            None
        );
    }

    #[test]
    fn capture_stop_waits_for_callback_lease_before_releasing_stream() {
        let backend = CallbackDrainBackend::new();
        let config = CaptureConfig {
            sample_rate_hz: 48_000,
            channel_count: 1,
            sample_format: InputSampleFormat::F32,
        };
        let (mut capture, _consumer) = CaptureSession::open(&backend, config, 8).unwrap();
        capture.start().unwrap();

        let health = backend.health.lock().unwrap().as_ref().unwrap().clone();
        let callback_lease = health.begin_callback().unwrap();
        let pause_called = Arc::clone(&backend.pause_called);
        let stream_dropped = Arc::clone(&backend.stream_dropped);
        let (finished_tx, finished_rx) = channel();

        let stopper = std::thread::spawn(move || {
            capture.stop().unwrap();
            finished_tx.send(()).unwrap();
        });

        let deadline = Instant::now() + Duration::from_secs(1);
        while health.state() != CaptureState::Stopped && Instant::now() < deadline {
            std::thread::yield_now();
        }

        assert_eq!(health.state(), CaptureState::Stopped);
        assert!(pause_called.load(Ordering::SeqCst));
        assert!(!stream_dropped.load(Ordering::SeqCst));
        assert!(matches!(finished_rx.try_recv(), Err(TryRecvError::Empty)));

        drop(callback_lease);
        finished_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        stopper.join().unwrap();
        assert!(stream_dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn pause_failure_waits_for_callback_lease_before_releasing_stream() {
        let backend = CallbackDrainBackend::with_pause_error(Some(CaptureStreamError::Other));
        let config = CaptureConfig {
            sample_rate_hz: 48_000,
            channel_count: 1,
            sample_format: InputSampleFormat::F32,
        };
        let (mut capture, _consumer) = CaptureSession::open(&backend, config, 8).unwrap();
        capture.start().unwrap();

        let health = backend.health.lock().unwrap().as_ref().unwrap().clone();
        let callback_lease = health.begin_callback().unwrap();
        let pause_called = Arc::clone(&backend.pause_called);
        let stream_dropped = Arc::clone(&backend.stream_dropped);
        let (finished_tx, finished_rx) = channel();

        let stopper = std::thread::spawn(move || {
            let result = capture.stop();
            finished_tx.send(result).unwrap();
        });

        let deadline = Instant::now() + Duration::from_secs(1);
        while health.state() != CaptureState::Failed && Instant::now() < deadline {
            std::thread::yield_now();
        }

        assert!(pause_called.load(Ordering::SeqCst));
        assert_eq!(health.state(), CaptureState::Failed);
        assert_eq!(health.failure_error(), Some(CaptureStreamError::Other));
        assert!(!stream_dropped.load(Ordering::SeqCst));
        assert!(matches!(finished_rx.try_recv(), Err(TryRecvError::Empty)));

        drop(callback_lease);
        assert_eq!(
            finished_rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            Err(CaptureControlError::Stream(CaptureStreamError::Other))
        );
        stopper.join().unwrap();
        assert!(stream_dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn capture_cancel_waits_for_callback_lease_before_releasing_stream() {
        let backend = CallbackDrainBackend::new();
        let config = CaptureConfig {
            sample_rate_hz: 48_000,
            channel_count: 1,
            sample_format: InputSampleFormat::F32,
        };
        let (mut capture, _consumer) = CaptureSession::open(&backend, config, 8).unwrap();
        capture.start().unwrap();

        let health = backend.health.lock().unwrap().as_ref().unwrap().clone();
        let callback_lease = health.begin_callback().unwrap();
        let stream_dropped = Arc::clone(&backend.stream_dropped);
        let (finished_tx, finished_rx) = channel();

        let stopper = std::thread::spawn(move || {
            capture.cancel();
            finished_tx.send(()).unwrap();
        });

        let deadline = Instant::now() + Duration::from_secs(1);
        while health.state() != CaptureState::Cancelled && Instant::now() < deadline {
            std::thread::yield_now();
        }

        assert_eq!(health.state(), CaptureState::Cancelled);
        assert!(!stream_dropped.load(Ordering::SeqCst));
        assert!(matches!(finished_rx.try_recv(), Err(TryRecvError::Empty)));

        drop(callback_lease);
        finished_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        stopper.join().unwrap();
        assert!(stream_dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn dropping_capture_session_waits_for_callback_lease_before_releasing_stream() {
        let backend = CallbackDrainBackend::new();
        let config = CaptureConfig {
            sample_rate_hz: 48_000,
            channel_count: 1,
            sample_format: InputSampleFormat::F32,
        };
        let (mut capture, _consumer) = CaptureSession::open(&backend, config, 8).unwrap();
        capture.start().unwrap();

        let health = backend.health.lock().unwrap().as_ref().unwrap().clone();
        let callback_lease = health.begin_callback().unwrap();
        let stream_dropped = Arc::clone(&backend.stream_dropped);
        let (finished_tx, finished_rx) = channel();

        let dropper = std::thread::spawn(move || {
            drop(capture);
            finished_tx.send(()).unwrap();
        });

        let deadline = Instant::now() + Duration::from_secs(1);
        while health.state() != CaptureState::Cancelled && Instant::now() < deadline {
            std::thread::yield_now();
        }

        assert_eq!(health.state(), CaptureState::Cancelled);
        assert!(!stream_dropped.load(Ordering::SeqCst));
        assert!(matches!(finished_rx.try_recv(), Err(TryRecvError::Empty)));

        drop(callback_lease);
        finished_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        dropper.join().unwrap();
        assert!(stream_dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn shutdown_waits_for_in_flight_sample_callbacks_before_returning() {
        use std::sync::mpsc::{channel, TryRecvError};

        let health = Arc::new(running_health());
        let callback = health.begin_callback().unwrap();
        let (stopped_tx, stopped_rx) = channel();
        let (finished_tx, finished_rx) = channel();

        let stop_health = Arc::clone(&health);
        let stopper = std::thread::spawn(move || {
            stop_health.set_stopped_if_active();
            stopped_tx.send(()).unwrap();
            stop_health.wait_for_callbacks();
            finished_tx.send(()).unwrap();
        });

        stopped_rx.recv().unwrap();
        assert_eq!(health.state(), CaptureState::Stopped);
        assert!(matches!(finished_rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(matches!(
            health.begin_callback(),
            Err(CaptureState::Stopped)
        ));

        drop(callback);
        finished_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        stopper.join().unwrap();
        assert_eq!(health.active_callbacks.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn later_xrun_does_not_hide_the_fatal_capture_failure_reason() {
        let health = running_health();

        health.report_stream_error(CaptureStreamError::PermissionDenied);
        health.report_stream_error(CaptureStreamError::Xrun);

        assert_eq!(health.state(), CaptureState::Failed);
        assert_eq!(
            health.failure_error(),
            Some(CaptureStreamError::PermissionDenied)
        );
    }

    #[test]
    fn late_stream_errors_after_terminal_states_do_not_change_error_diagnostics() {
        for terminal in [
            CaptureState::Stopped,
            CaptureState::Cancelled,
            CaptureState::Failed,
        ] {
            let health = CaptureHealth::new();
            match terminal {
                CaptureState::Stopped => health.set_stopped_if_active(),
                CaptureState::Cancelled => health.set_cancelled_if_active(),
                CaptureState::Failed => {
                    health.set_failed_if_active(CaptureStreamError::PermissionDenied)
                }
                _ => unreachable!(),
            }

            let previous_last_error = health.last_error();
            let previous_failure_error = health.failure_error();
            health.report_stream_error(CaptureStreamError::Xrun);
            health.report_stream_error(CaptureStreamError::PermissionDenied);

            assert_eq!(health.state(), terminal);
            assert_eq!(health.last_error(), previous_last_error);
            assert_eq!(health.failure_error(), previous_failure_error);
            assert_eq!(health.xrun_count(), 0);
        }
    }

    #[test]
    fn concurrent_xrun_and_callback_failure_keep_the_failure_diagnostic_atomic() {
        for _ in 0..128 {
            let health = Arc::new(running_health());
            let start = Arc::new(Barrier::new(3));

            let xrun_health = Arc::clone(&health);
            let xrun_start = Arc::clone(&start);
            let xrun = std::thread::spawn(move || {
                xrun_start.wait();
                xrun_health.report_stream_error(CaptureStreamError::Xrun);
            });

            let callback_health = Arc::clone(&health);
            let callback_start = Arc::clone(&start);
            let callback = std::thread::spawn(move || {
                callback_start.wait();
                callback_health.report_callback_input_error();
            });

            start.wait();
            xrun.join().unwrap();
            callback.join().unwrap();

            assert_eq!(health.state(), CaptureState::Failed);
            assert_eq!(
                health.failure_error(),
                Some(CaptureStreamError::InvalidInput)
            );
            assert_eq!(
                health.last_error(),
                Some(CaptureStreamError::InvalidInput)
            );
            assert!(health.xrun_count() <= 1);
        }
    }

    #[test]
    fn callback_input_failure_publishes_state_and_reason_together() {
        let health = running_health();

        health.report_callback_input_error();

        assert_eq!(health.state(), CaptureState::Failed);
        assert_eq!(
            health.failure_error(),
            Some(CaptureStreamError::InvalidInput)
        );
        assert_eq!(
            health.last_error(),
            Some(CaptureStreamError::InvalidInput)
        );
    }

    #[test]
    fn repeated_xruns_are_counted_after_capture_is_already_degraded() {
        let health = running_health();

        health.report_stream_error(CaptureStreamError::Xrun);
        health.report_stream_error(CaptureStreamError::Xrun);

        assert_eq!(health.state(), CaptureState::RunningDegraded);
        assert_eq!(health.xrun_count(), 2);
        assert_eq!(health.last_error(), Some(CaptureStreamError::Xrun));
    }

    #[test]
    fn xrun_counter_saturates_at_u64_maximum() {
        let health = running_health();
        health.xrun_count.store(u64::MAX, Ordering::Relaxed);

        health.report_stream_error(CaptureStreamError::Xrun);

        assert_eq!(health.xrun_count(), u64::MAX);
        assert_eq!(health.state(), CaptureState::RunningDegraded);
    }
}
