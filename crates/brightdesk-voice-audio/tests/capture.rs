use brightdesk_voice_audio::buffer::BufferConfigError;
use brightdesk_voice_audio::capture::{
    ingest_interleaved_f32, ingest_interleaved_i16, CaptureBackend, CaptureConfig,
    CaptureControlError, CaptureHealth, CaptureIngestError, CaptureOpenError, CaptureSession,
    CaptureState, CaptureStreamControl, CaptureStreamError, InputSampleFormat,
};
use brightdesk_voice_audio::spsc::SpscProducer;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct FakeStreamState {
    playing: AtomicBool,
    play_calls: AtomicUsize,
    pause_calls: AtomicUsize,
    drop_calls: AtomicUsize,
    play_error: AtomicU8,
    play_callback_error: AtomicU8,
    play_error_after_callbacks: AtomicU8,
    pause_error: AtomicU8,
    pause_callback_error: AtomicU8,
    drop_error: AtomicU8,
}

struct FakeStream(Arc<FakeStreamState>, Arc<CaptureHealth>);

impl CaptureStreamControl for FakeStream {
    fn play(&self) -> Result<(), CaptureStreamError> {
        self.0.play_calls.fetch_add(1, Ordering::Relaxed);
        let error = self.0.play_error.load(Ordering::Relaxed);
        if error != 0 {
            return Err(CaptureStreamError::from_code(error).unwrap());
        }
        let callback_error = self.0.play_callback_error.load(Ordering::Relaxed);
        if let Some(error) = CaptureStreamError::from_code(callback_error) {
            self.1.report_stream_error(error);
        }
        let error_after_callbacks = self.0.play_error_after_callbacks.load(Ordering::Relaxed);
        if error_after_callbacks != 0 {
            return Err(CaptureStreamError::from_code(error_after_callbacks).unwrap());
        }
        self.0.playing.store(true, Ordering::Release);
        Ok(())
    }

    fn pause(&self) -> Result<(), CaptureStreamError> {
        self.0.pause_calls.fetch_add(1, Ordering::Relaxed);
        let callback_error = self.0.pause_callback_error.load(Ordering::Relaxed);
        if let Some(error) = CaptureStreamError::from_code(callback_error) {
            self.1.report_stream_error(error);
        }
        let error = self.0.pause_error.load(Ordering::Relaxed);
        if error != 0 {
            return Err(CaptureStreamError::from_code(error).unwrap());
        }
        self.0.playing.store(false, Ordering::Release);
        Ok(())
    }
}

impl Drop for FakeStream {
    fn drop(&mut self) {
        self.0.drop_calls.fetch_add(1, Ordering::Relaxed);
        self.0.playing.store(false, Ordering::Release);
        let error = self.0.drop_error.load(Ordering::Relaxed);
        if let Some(error) = CaptureStreamError::from_code(error) {
            self.1.report_stream_error(error);
        }
    }
}

#[derive(Clone, Default)]
struct FakeBackend {
    state: Arc<FakeStreamState>,
    producer: Arc<Mutex<Option<SpscProducer>>>,
    health: Arc<Mutex<Option<Arc<CaptureHealth>>>>,
    build_calls: Arc<AtomicUsize>,
    open_error: Arc<Mutex<Option<CaptureStreamError>>>,
}

impl FakeBackend {
    fn send_i16(&self, samples: &[i16], channels: usize) -> Result<(), CaptureIngestError> {
        let mut producer = self.producer.lock().unwrap();
        ingest_interleaved_i16(
            producer.as_mut().unwrap(),
            self.health.lock().unwrap().as_ref().unwrap(),
            samples,
            channels,
        )
    }

    fn send_f32(&self, samples: &[f32], channels: usize) -> Result<(), CaptureIngestError> {
        let mut producer = self.producer.lock().unwrap();
        ingest_interleaved_f32(
            producer.as_mut().unwrap(),
            self.health.lock().unwrap().as_ref().unwrap(),
            samples,
            channels,
        )
    }

    fn report_stream_error(&self, error: CaptureStreamError) {
        self.health
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .report_stream_error(error);
    }
}

impl CaptureBackend for FakeBackend {
    type Stream = FakeStream;

    fn build_input_stream(
        &self,
        config: CaptureConfig,
        producer: SpscProducer,
        health: Arc<CaptureHealth>,
    ) -> Result<Self::Stream, CaptureStreamError> {
        self.build_calls.fetch_add(1, Ordering::Relaxed);
        assert!(config.sample_rate_hz > 0);
        *self.producer.lock().unwrap() = Some(producer);
        *self.health.lock().unwrap() = Some(Arc::clone(&health));

        if let Some(error) = *self.open_error.lock().unwrap() {
            return Err(error);
        }

        Ok(FakeStream(Arc::clone(&self.state), health))
    }
}

fn config(sample_format: InputSampleFormat) -> CaptureConfig {
    CaptureConfig {
        sample_rate_hz: 48_000,
        channel_count: 2,
        sample_format,
    }
}

#[test]
fn validates_sample_rate_and_channel_count_before_opening_backend() {
    let backend = FakeBackend::default();
    let invalid_rate = CaptureConfig {
        sample_rate_hz: 0,
        channel_count: 2,
        sample_format: InputSampleFormat::I16,
    };
    let invalid_channels = CaptureConfig {
        sample_rate_hz: 48_000,
        channel_count: 0,
        sample_format: InputSampleFormat::I16,
    };

    assert!(matches!(
        CaptureSession::open(&backend, invalid_rate, 16),
        Err(CaptureOpenError::InvalidConfiguration)
    ));
    assert!(matches!(
        CaptureSession::open(&backend, invalid_channels, 16),
        Err(CaptureOpenError::InvalidConfiguration)
    ));
    assert_eq!(backend.build_calls.load(Ordering::Relaxed), 0);
}

#[test]
fn rejects_zero_or_oversized_ring_capacity_before_opening_backend() {
    let backend = FakeBackend::default();

    assert!(matches!(
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 0),
        Err(CaptureOpenError::Buffer(BufferConfigError::ZeroCapacity))
    ));
    assert_eq!(backend.build_calls.load(Ordering::Relaxed), 0);
}

#[test]
fn stream_is_built_paused_and_starts_only_after_explicit_start() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 16).unwrap();

    assert_eq!(session.health().state(), CaptureState::Prepared);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.play_calls.load(Ordering::Relaxed), 0);

    session.start().unwrap();

    assert_eq!(session.health().state(), CaptureState::Running);
    assert!(backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.play_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn converts_i16_stereo_callback_input_and_preserves_fifo_samples() {
    let backend = FakeBackend::default();
    let (mut session, mut consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    backend
        .send_i16(&[8_192, 8_192, 16_384, 16_384], 2)
        .unwrap();

    let mut output = [0.0; 2];
    assert_eq!(consumer.try_pop(&mut output), 2);
    assert_eq!(output, [0.25, 0.5]);
}

#[test]
fn converts_f32_stereo_callback_input_and_preserves_fifo_samples() {
    let backend = FakeBackend::default();
    let (mut session, mut consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::F32), 8).unwrap();
    session.start().unwrap();

    backend.send_f32(&[0.1, 0.3, -0.5, 0.5], 2).unwrap();

    let mut output = [0.0; 2];
    assert_eq!(consumer.try_pop(&mut output), 2);
    assert!((output[0] - 0.2).abs() < 0.000001);
    assert_eq!(output[1], 0.0);
}

#[test]
fn callback_overflow_rejects_whole_block_and_records_dropped_mono_samples() {
    let backend = FakeBackend::default();
    let (mut session, mut consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 2).unwrap();
    session.start().unwrap();

    backend
        .send_i16(&[8_192, 8_192, 16_384, 16_384], 2)
        .unwrap();
    assert_eq!(
        backend.send_i16(&[24_576, 24_576], 2),
        Err(CaptureIngestError::Full {
            requested: 1,
            available: 0,
        })
    );
    assert_eq!(session.health().dropped_samples(), 1);

    let mut output = [0.0; 2];
    assert_eq!(consumer.try_pop(&mut output), 2);
    assert_eq!(output, [0.25, 0.5]);
}

#[test]
fn malformed_or_non_finite_callback_audio_is_rejected_without_partial_publish() {
    let backend = FakeBackend::default();
    let (mut session, mut consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::F32), 8).unwrap();
    session.start().unwrap();

    assert_eq!(
        backend.send_f32(&[0.1, 0.2, f32::NAN, 0.4], 2),
        Err(CaptureIngestError::NonFiniteSample { index: 2 })
    );
    assert_eq!(
        backend.send_i16(&[1, 2, 3], 2),
        Err(CaptureIngestError::IncompleteFrame {
            sample_count: 3,
            channel_count: 2,
        })
    );
    assert_eq!(consumer.try_pop(&mut [0.0; 4]), 0);
}

#[test]
fn stream_route_change_is_degraded_but_remains_running() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    backend.report_stream_error(CaptureStreamError::DeviceChanged);

    assert_eq!(session.health().state(), CaptureState::RunningDegraded);
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::DeviceChanged)
    );
    assert!(backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn permission_denial_marks_capture_failed_without_exposing_audio() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    backend.report_stream_error(CaptureStreamError::PermissionDenied);

    assert_eq!(session.health().state(), CaptureState::Failed);
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::PermissionDenied)
    );
}

#[test]
fn stop_pauses_and_drops_stream_and_is_idempotent() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    session.stop().unwrap();
    session.stop().unwrap();

    assert_eq!(session.health().state(), CaptureState::Stopped);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.pause_calls.load(Ordering::Relaxed), 1);
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn cancel_drops_stream_and_is_idempotent() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    session.cancel();
    session.cancel();

    assert_eq!(session.health().state(), CaptureState::Cancelled);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn play_failure_is_reported_and_stream_is_released() {
    let backend = FakeBackend::default();
    backend
        .state
        .play_error
        .store(CaptureStreamError::DeviceBusy as u8, Ordering::Relaxed);
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();

    assert_eq!(
        session.start(),
        Err(CaptureControlError::Stream(CaptureStreamError::DeviceBusy))
    );
    assert_eq!(session.health().state(), CaptureState::Failed);
    session.cancel();
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn start_failure_is_terminal_even_for_non_fatal_stream_errors() {
    let backend = FakeBackend::default();
    backend
        .state
        .play_error
        .store(CaptureStreamError::RealtimeDenied as u8, Ordering::Relaxed);
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();

    assert_eq!(
        session.start(),
        Err(CaptureControlError::Stream(
            CaptureStreamError::RealtimeDenied
        ))
    );
    assert_eq!(session.health().state(), CaptureState::Failed);
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::RealtimeDenied)
    );
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn backend_open_failure_is_returned_without_a_session() {
    let backend = FakeBackend::default();
    *backend.open_error.lock().unwrap() = Some(CaptureStreamError::HostUnavailable);

    assert!(matches!(
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8),
        Err(CaptureOpenError::Backend(
            CaptureStreamError::HostUnavailable
        ))
    ));
}

#[test]
fn session_cannot_be_started_twice_or_restarted_after_stop() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();

    session.start().unwrap();
    assert_eq!(
        session.start(),
        Err(CaptureControlError::InvalidState(CaptureState::Running))
    );

    session.stop().unwrap();
    assert_eq!(
        session.start(),
        Err(CaptureControlError::InvalidState(CaptureState::Stopped))
    );
}

#[test]
fn rejects_ring_capacity_above_the_fixed_four_mib_limit() {
    let backend = FakeBackend::default();

    assert!(matches!(
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 1_048_577),
        Err(CaptureOpenError::Buffer(
            BufferConfigError::CapacityTooLarge {
                requested: 1_048_577,
                maximum: 1_048_576,
            }
        ))
    ));
    assert_eq!(backend.build_calls.load(Ordering::Relaxed), 0);
}

#[test]
fn dropping_an_active_session_releases_the_stream_and_marks_cancelled() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    let health = Arc::clone(backend.health.lock().unwrap().as_ref().unwrap());
    drop(session);

    assert_eq!(health.state(), CaptureState::Cancelled);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn pause_failure_still_releases_stream_and_marks_session_failed() {
    let backend = FakeBackend::default();
    backend
        .state
        .pause_error
        .store(CaptureStreamError::DeviceBusy as u8, Ordering::Relaxed);
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    assert_eq!(
        session.stop(),
        Err(CaptureControlError::Stream(CaptureStreamError::DeviceBusy))
    );
    assert_eq!(session.health().state(), CaptureState::Failed);
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::DeviceBusy)
    );
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn pause_error_does_not_mask_prior_fatal_callback_failure() {
    let backend = FakeBackend::default();
    backend.state.pause_callback_error.store(
        CaptureStreamError::PermissionDenied as u8,
        Ordering::Relaxed,
    );
    backend
        .state
        .pause_error
        .store(CaptureStreamError::Xrun as u8, Ordering::Relaxed);
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    assert_eq!(
        session.stop(),
        Err(CaptureControlError::Stream(
            CaptureStreamError::PermissionDenied
        ))
    );
    assert_eq!(session.health().state(), CaptureState::Failed);
    assert_eq!(
        session.health().failure_error(),
        Some(CaptureStreamError::PermissionDenied)
    );
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::Xrun)
    );
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn cancel_marks_terminal_state_before_releasing_stream() {
    let backend = FakeBackend::default();
    backend.state.drop_error.store(
        CaptureStreamError::PermissionDenied as u8,
        Ordering::Relaxed,
    );
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();
    let health = Arc::clone(backend.health.lock().unwrap().as_ref().unwrap());

    session.cancel();

    assert_eq!(health.state(), CaptureState::Cancelled);
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn stop_marks_terminal_state_before_releasing_stream() {
    let backend = FakeBackend::default();
    backend.state.drop_error.store(
        CaptureStreamError::PermissionDenied as u8,
        Ordering::Relaxed,
    );
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();
    let health = Arc::clone(backend.health.lock().unwrap().as_ref().unwrap());

    session.stop().unwrap();

    assert_eq!(health.state(), CaptureState::Stopped);
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn callback_fatal_error_during_play_releases_stream() {
    let backend = FakeBackend::default();
    backend.state.play_callback_error.store(
        CaptureStreamError::PermissionDenied as u8,
        Ordering::Relaxed,
    );
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();

    assert_eq!(
        session.start(),
        Err(CaptureControlError::Stream(
            CaptureStreamError::PermissionDenied
        ))
    );
    assert_eq!(session.health().state(), CaptureState::Failed);
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn xrun_error_code_is_stable_and_round_trips() {
    assert_eq!(CaptureStreamError::Xrun as u8, 13);
    assert_eq!(
        CaptureStreamError::from_code(13),
        Some(CaptureStreamError::Xrun)
    );
}

#[test]
fn xrun_marks_capture_degraded_and_increments_content_free_counter() {
    let backend = FakeBackend::default();
    let (mut session, mut consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    backend.report_stream_error(CaptureStreamError::Xrun);
    backend.report_stream_error(CaptureStreamError::Xrun);

    assert_eq!(session.health().state(), CaptureState::RunningDegraded);
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::Xrun)
    );
    assert_eq!(session.health().xrun_count(), 2);
    assert!(backend.state.playing.load(Ordering::Acquire));

    backend.send_i16(&[8_192, 8_192], 2).unwrap();
    let mut output = [0.0; 1];
    assert_eq!(consumer.try_pop(&mut output), 1);
    assert_eq!(output, [0.25]);
}

#[test]
fn late_xrun_does_not_reopen_a_stopped_capture_session() {
    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();
    session.stop().unwrap();

    backend.report_stream_error(CaptureStreamError::Xrun);

    assert_eq!(session.health().state(), CaptureState::Stopped);
    assert_eq!(session.health().xrun_count(), 1);
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn invalid_input_has_a_stable_fatal_error_code_separate_from_xrun() {
    assert_eq!(CaptureStreamError::Xrun as u8, 13);
    assert_eq!(CaptureStreamError::InvalidInput as u8, 14);
    assert_eq!(
        CaptureStreamError::from_code(13),
        Some(CaptureStreamError::Xrun)
    );
    assert_eq!(
        CaptureStreamError::from_code(14),
        Some(CaptureStreamError::InvalidInput)
    );

    let backend = FakeBackend::default();
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();
    session.start().unwrap();

    backend.report_stream_error(CaptureStreamError::InvalidInput);

    assert_eq!(session.health().state(), CaptureState::Failed);
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::InvalidInput)
    );
    assert_eq!(session.health().xrun_count(), 0);
}

#[test]
fn start_returns_callback_failure_when_play_also_returns_a_later_error() {
    let backend = FakeBackend::default();
    backend.state.play_callback_error.store(
        CaptureStreamError::PermissionDenied as u8,
        Ordering::Relaxed,
    );
    backend
        .state
        .play_error_after_callbacks
        .store(CaptureStreamError::Xrun as u8, Ordering::Relaxed);
    let (mut session, _consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();

    assert_eq!(
        session.start(),
        Err(CaptureControlError::Stream(
            CaptureStreamError::PermissionDenied
        ))
    );
    assert_eq!(session.health().state(), CaptureState::Failed);
    assert_eq!(
        session.health().failure_error(),
        Some(CaptureStreamError::PermissionDenied)
    );
    assert_eq!(
        session.health().last_error(),
        Some(CaptureStreamError::Xrun)
    );
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(backend.state.drop_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn callback_input_is_rejected_before_start_and_after_capture_is_cancelled() {
    let backend = FakeBackend::default();
    let (mut session, mut consumer) =
        CaptureSession::open(&backend, config(InputSampleFormat::I16), 8).unwrap();

    assert_eq!(
        backend.send_i16(&[8_192, 8_192], 2),
        Err(CaptureIngestError::NotRunning(CaptureState::Prepared))
    );
    let mut output = [0.0; 1];
    assert_eq!(consumer.try_pop(&mut output), 0);

    session.start().unwrap();
    backend.send_i16(&[8_192, 8_192], 2).unwrap();
    assert_eq!(consumer.try_pop(&mut output), 1);
    assert_eq!(output[0], 0.25);

    session.cancel();
    assert_eq!(
        backend.send_i16(&[16_384, 16_384], 2),
        Err(CaptureIngestError::NotRunning(CaptureState::Cancelled))
    );
    assert_eq!(consumer.try_pop(&mut output), 0);
}
