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
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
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
    state: AtomicU8,
    // Serializes error diagnostics with terminal lifecycle transitions. The
    // CPAL sample callback never touches this gate; backend error callbacks
    // perform only a short atomic critical section.
    error_update_lock: AtomicBool,
    last_error: AtomicU8,
    failure_error: AtomicU8,
    dropped_samples: AtomicU64,
    xrun_count: AtomicU64,
}

impl CaptureHealth {
    fn new() -> Self {
        Self {
            state: AtomicU8::new(CaptureState::Prepared as u8),
            error_update_lock: AtomicBool::new(false),
            last_error: AtomicU8::new(0),
            failure_error: AtomicU8::new(0),
            dropped_samples: AtomicU64::new(0),
            xrun_count: AtomicU64::new(0),
        }
    }

    /// Returns the latest lifecycle state.
    pub fn state(&self) -> CaptureState {
        CaptureState::from_code(self.state.load(Ordering::Acquire))
    }

    /// Returns the last normalized backend error, if one has occurred.
    pub fn last_error(&self) -> Option<CaptureStreamError> {
        CaptureStreamError::from_code(self.last_error.load(Ordering::Acquire))
    }

    /// Returns the first error that caused this capture session to fail.
    ///
    /// This is separate from `last_error`, which continues to show the latest
    /// backend notification. The failure reason is published before `Failed`.
    pub fn failure_error(&self) -> Option<CaptureStreamError> {
        if self.state() != CaptureState::Failed {
            return None;
        }

        // The winning transition to Failed publishes its reason immediately
        // after the state compare-exchange. Wait for that publication rather
        // than exposing a transient empty reason to another thread.
        loop {
            if let Some(error) =
                CaptureStreamError::from_code(self.failure_error.load(Ordering::Acquire))
            {
                return Some(error);
            }
            std::hint::spin_loop();
        }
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

    fn lock_error_updates(&self) {
        while self
            .error_update_lock
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            std::hint::spin_loop();
        }
    }

    fn unlock_error_updates(&self) {
        self.error_update_lock.store(false, Ordering::Release);
    }

    /// Marks malformed callback PCM as a fatal input error without taking the
    /// backend-error gate. This path runs on the audio sample callback and
    /// must remain lock-free.
    pub(crate) fn report_callback_input_error(&self) {
        loop {
            let current_code = self.state.load(Ordering::Acquire);
            let current = CaptureState::from_code(current_code);
            if !matches!(
                current,
                CaptureState::Prepared | CaptureState::Running | CaptureState::RunningDegraded
            ) {
                return;
            }

            if self
                .state
                .compare_exchange_weak(
                    current_code,
                    CaptureState::Failed as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                // Only the state-transition winner publishes the reason, so
                // a racing backend error cannot reserve a different failure.
                self.record_failure_error(CaptureStreamError::InvalidInput);
                self.last_error
                    .store(CaptureStreamError::InvalidInput as u8, Ordering::Release);
                return;
            }
        }
    }

    /// Records a stream error without retaining platform text or audio content.
    ///
    /// DeviceChanged, RealtimeDenied, and Xrun are non-fatal notifications:
    /// capture remains active but becomes visibly degraded. Each Xrun is also
    /// counted without retaining audio. Terminal transitions share a short
    /// atomic gate with this method, so a delayed error cannot race stop,
    /// cancellation, or failure and alter diagnostics after shutdown.
    pub fn report_stream_error(&self, error: CaptureStreamError) {
        self.lock_error_updates();

        let current = self.state();
        if matches!(
            current,
            CaptureState::Stopped | CaptureState::Cancelled | CaptureState::Failed
        ) {
            self.unlock_error_updates();
            return;
        }

        loop {
            let current_code = self.state.load(Ordering::Acquire);
            let current = CaptureState::from_code(current_code);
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

            if next == current {
                if matches!(current, CaptureState::Prepared | CaptureState::RunningDegraded) {
                    self.last_error.store(error as u8, Ordering::Release);
                    if error == CaptureStreamError::Xrun {
                        let _ = self.xrun_count.fetch_update(
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                            |current| Some(current.saturating_add(1)),
                        );
                    }
                }
                break;
            }

            if self
                .state
                .compare_exchange_weak(
                    current_code,
                    next as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                self.last_error.store(error as u8, Ordering::Release);
                if error == CaptureStreamError::Xrun {
                    let _ = self.xrun_count.fetch_update(
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                        |current| Some(current.saturating_add(1)),
                    );
                }
                if next == CaptureState::Failed {
                    // The thread that wins the state transition also owns its
                    // failure reason; readers wait for this immediate publish.
                    self.record_failure_error(error);
                }
                break;
            }
        }

        self.unlock_error_updates();
    }

    fn record_failure_error(&self, error: CaptureStreamError) {
        let _ = self.failure_error.compare_exchange(
            0,
            error as u8,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    fn record_dropped_samples(&self, count: usize) {
        let count = count as u64;
        let _ = self.dropped_samples.fetch_update(
            Ordering::Relaxed,
            Ordering::Relaxed,
            |current| Some(current.saturating_add(count)),
        );
    }

    fn transition(&self, expected: CaptureState, next: CaptureState) -> Result<(), CaptureState> {
        self.state
            .compare_exchange(
                expected as u8,
                next as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(CaptureState::from_code)
    }

    fn set_stopped_if_active(&self) {
        self.lock_error_updates();
        loop {
            let current_code = self.state.load(Ordering::Acquire);
            let current = CaptureState::from_code(current_code);
            if !matches!(
                current,
                CaptureState::Prepared | CaptureState::Running | CaptureState::RunningDegraded
            ) {
                break;
            }
            if self
                .state
                .compare_exchange_weak(
                    current_code,
                    CaptureState::Stopped as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                break;
            }
        }
        self.unlock_error_updates();
    }

    fn set_failed_if_active(&self, error: CaptureStreamError) {
        self.lock_error_updates();
        loop {
            let current_code = self.state.load(Ordering::Acquire);
            let current = CaptureState::from_code(current_code);
            if !matches!(
                current,
                CaptureState::Prepared | CaptureState::Running | CaptureState::RunningDegraded
            ) {
                break;
            }
            if self
                .state
                .compare_exchange_weak(
                    current_code,
                    CaptureState::Failed as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                self.record_failure_error(error);
                break;
            }
        }
        self.unlock_error_updates();
    }

    fn set_cancelled_if_active(&self) {
        self.lock_error_updates();
        loop {
            let current_code = self.state.load(Ordering::Acquire);
            let current = CaptureState::from_code(current_code);
            if !matches!(
                current,
                CaptureState::Prepared | CaptureState::Running | CaptureState::RunningDegraded
            ) {
                break;
            }
            if self
                .state
                .compare_exchange_weak(
                    current_code,
                    CaptureState::Cancelled as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                break;
            }
        }
        self.unlock_error_updates();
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
            Self::Full { requested, available } => write!(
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

        let buffer = SpscSampleBuffer::new(ring_capacity_samples)
            .map_err(CaptureOpenError::Buffer)?;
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

    /// Stops capture, pauses the backend stream, and releases its handle.
    ///
    /// Repeated stop calls are harmless. Stopping a failed stream releases its
    /// handle while preserving the original failure state.
    pub fn stop(&mut self) -> Result<(), CaptureControlError> {
        match self.health.state() {
            CaptureState::Stopped | CaptureState::Cancelled => return Ok(()),
            CaptureState::Failed => {
                self.stream.take();
                return Ok(());
            }
            CaptureState::Prepared => {
                // Publish the terminal state before releasing the backend.
                // A late error callback during stream destruction must not
                // turn a user-requested stop into a failed session.
                self.health.set_stopped_if_active();
                self.stream.take();
                return Ok(());
            }
            CaptureState::Running | CaptureState::RunningDegraded => {}
        }

        if let Some(stream) = self.stream.as_ref() {
            if let Err(error) = stream.pause() {
                self.health.report_stream_error(error);
                self.stream.take();
                self.health.set_stopped_if_active();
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
        self.stream.take();
        Ok(())
    }

    /// Cancels capture and releases the stream without waiting for the worker.
    ///
    /// Repeated cancellation is harmless. A prior Failed or Stopped result is
    /// preserved so the original outcome remains visible to the product.
    pub fn cancel(&mut self) {
        // Mark cancellation first so late callbacks cannot replace the
        // terminal user-requested outcome with a backend failure.
        self.health.set_cancelled_if_active();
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
    let state = health.state();
    if !matches!(state, CaptureState::Running | CaptureState::RunningDegraded) {
        return Err(CaptureIngestError::NotRunning(state));
    }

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
    let state = health.state();
    if !matches!(state, CaptureState::Running | CaptureState::RunningDegraded) {
        return Err(CaptureIngestError::NotRunning(state));
    }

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

    #[test]
    fn later_xrun_does_not_hide_the_fatal_capture_failure_reason() {
        let health = CaptureHealth::new();
        health
            .state
            .store(CaptureState::Running as u8, Ordering::Release);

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
            health.state.store(terminal as u8, Ordering::Release);

            health.report_stream_error(CaptureStreamError::Xrun);
            health.report_stream_error(CaptureStreamError::PermissionDenied);

            assert_eq!(health.state(), terminal);
            assert_eq!(health.last_error(), None);
            assert_eq!(health.xrun_count(), 0);
        }
    }

    #[test]
    fn error_callback_serializes_with_a_concurrent_terminal_transition() {
        let health = Arc::new(CaptureHealth::new());
        health
            .state
            .store(CaptureState::Running as u8, Ordering::Release);

        // Simulate a stop transition owning the short critical section while
        // a delayed backend error callback arrives on another thread.
        health.lock_error_updates();
        let callback_health = Arc::clone(&health);
        let callback = std::thread::spawn(move || {
            callback_health.report_stream_error(CaptureStreamError::Xrun);
        });

        health
            .state
            .store(CaptureState::Stopped as u8, Ordering::Release);
        health.unlock_error_updates();
        callback.join().unwrap();

        assert_eq!(health.state(), CaptureState::Stopped);
        assert_eq!(health.last_error(), None);
        assert_eq!(health.xrun_count(), 0);
    }

    #[test]
    fn callback_input_failure_does_not_wait_for_the_error_update_gate() {
        let health = CaptureHealth::new();
        health
            .state
            .store(CaptureState::Running as u8, Ordering::Release);
        health.lock_error_updates();

        health.report_callback_input_error();

        assert_eq!(health.state(), CaptureState::Failed);
        assert_eq!(
            health.failure_error(),
            Some(CaptureStreamError::InvalidInput)
        );
        assert_eq!(health.last_error(), Some(CaptureStreamError::InvalidInput));
        health.unlock_error_updates();
    }

    #[test]
    fn repeated_xruns_are_counted_after_capture_is_already_degraded() {
        let health = CaptureHealth::new();
        health
            .state
            .store(CaptureState::Running as u8, Ordering::Release);

        health.report_stream_error(CaptureStreamError::Xrun);
        health.report_stream_error(CaptureStreamError::Xrun);

        assert_eq!(health.state(), CaptureState::RunningDegraded);
        assert_eq!(health.xrun_count(), 2);
        assert_eq!(health.last_error(), Some(CaptureStreamError::Xrun));
    }

    #[test]
    fn xrun_counter_saturates_at_u64_maximum() {
        let health = CaptureHealth::new();
        health
            .state
            .store(CaptureState::Running as u8, Ordering::Release);
        health.xrun_count.store(u64::MAX, Ordering::Relaxed);

        health.report_stream_error(CaptureStreamError::Xrun);

        assert_eq!(health.xrun_count(), u64::MAX);
        assert_eq!(health.state(), CaptureState::RunningDegraded);
    }
}
