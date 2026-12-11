use brightdesk_voice_audio::{
    capture::{
        ingest_interleaved_f32, CaptureBackend, CaptureConfig, CaptureControlError, CaptureHealth,
        CaptureState, CaptureStreamControl, CaptureStreamError, InputSampleFormat,
    },
    dictation::{DictationSession, DictationSessionError},
    spsc::SpscProducer,
};
use brightdesk_voice_core::{
    dictation_button::{DictationButtonAction, DictationButtonState},
    testing::ScriptedRecognizer,
    AudioFormat, Confidence, LanguageSelection, LanguageTag, PcmSampleFormat,
    RecognitionAudioQualityIssue, RecognitionMode, RecognitionRequest, RecognitionSessionEvent,
    RecognizerCapabilities, SegmentFinality, TranscriptSegment,
};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct FakeBackendState {
    playing: AtomicBool,
    play_error: AtomicU8,
    pause_error: AtomicU8,
    producer: Mutex<Option<SpscProducer>>,
    health: Mutex<Option<Arc<CaptureHealth>>>,
}

#[derive(Clone, Default)]
struct FakeBackend {
    state: Arc<FakeBackendState>,
}

struct FakeStream(Arc<FakeBackendState>);

impl CaptureStreamControl for FakeStream {
    fn play(&self) -> Result<(), CaptureStreamError> {
        let error = self.0.play_error.load(Ordering::Acquire);
        if let Some(error) = CaptureStreamError::from_code(error) {
            return Err(error);
        }
        self.0.playing.store(true, Ordering::Release);
        Ok(())
    }

    fn pause(&self) -> Result<(), CaptureStreamError> {
        let error = self.0.pause_error.load(Ordering::Acquire);
        if let Some(error) = CaptureStreamError::from_code(error) {
            return Err(error);
        }
        self.0.playing.store(false, Ordering::Release);
        Ok(())
    }
}

impl Drop for FakeStream {
    fn drop(&mut self) {
        self.0.playing.store(false, Ordering::Release);
    }
}

impl FakeBackend {
    fn send(&self, samples: &[f32]) {
        let health = self.state.health.lock().unwrap().as_ref().unwrap().clone();
        let mut producer = self.state.producer.lock().unwrap();
        ingest_interleaved_f32(producer.as_mut().unwrap(), &health, samples, 1).unwrap();
    }
}

impl CaptureBackend for FakeBackend {
    type Stream = FakeStream;

    fn build_input_stream(
        &self,
        _config: CaptureConfig,
        producer: SpscProducer,
        health: Arc<CaptureHealth>,
    ) -> Result<Self::Stream, CaptureStreamError> {
        *self.state.producer.lock().unwrap() = Some(producer);
        *self.state.health.lock().unwrap() = Some(health);
        Ok(FakeStream(Arc::clone(&self.state)))
    }
}

fn config() -> CaptureConfig {
    CaptureConfig {
        sample_rate_hz: 16_000,
        channel_count: 1,
        sample_format: InputSampleFormat::F32,
    }
}

fn request() -> RecognitionRequest {
    RecognitionRequest::new(
        AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
        RecognitionMode::Streaming,
        LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
        Confidence::from_basis_points(8_000).unwrap(),
        false,
    )
}

fn recognizer() -> ScriptedRecognizer {
    recognizer_with_timeout(false)
}

fn timeout_recognizer() -> ScriptedRecognizer {
    recognizer_with_timeout(true)
}

fn recognizer_with_timeout(automatic_timeout: bool) -> ScriptedRecognizer {
    let capabilities = RecognizerCapabilities::new(
        "brightdesk.dictation-session-test",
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
    .unwrap();
    let partial = TranscriptSegment::try_new(
        1,
        "hello",
        Some(LanguageTag::parse("en-AU").unwrap()),
        SegmentFinality::Partial,
        Some(0),
        Some(120),
    )
    .unwrap();
    let final_segment = TranscriptSegment::try_new(
        2,
        "hello there",
        Some(LanguageTag::parse("en-AU").unwrap()),
        SegmentFinality::Final,
        Some(0),
        Some(240),
    )
    .unwrap();
    if automatic_timeout {
        let provisional = TranscriptSegment::try_new(
            3,
            "unfinished words",
            Some(LanguageTag::parse("en-AU").unwrap()),
            SegmentFinality::Partial,
            Some(240),
            Some(360),
        )
        .unwrap();
        ScriptedRecognizer::new_with_automatic_timeout(
            capabilities,
            vec![partial],
            vec![final_segment, provisional],
        )
    } else {
        ScriptedRecognizer::new(capabilities, vec![partial], vec![final_segment])
    }
}

#[test]
fn automatic_timeout_stops_capture_and_preserves_only_final_segments() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &timeout_recognizer(), 16)
            .unwrap();
    session.start().unwrap();
    // More samples are queued than one worker batch can process. Once the
    // recognizer declares timeout, the remainder must not enter that session.
    backend.send(&[0.25; 40]);

    let batch = session.process_next().unwrap();

    assert_eq!(batch.input_samples(), 16);
    assert_eq!(
        batch.session_event(),
        Some(RecognitionSessionEvent::AutomaticTimeout)
    );
    assert_eq!(session.capture_state(), CaptureState::Stopped);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert!(session.worker_is_closed());
    assert_eq!(session.queued_input_samples(), 0);

    let finalized = session.take_automatic_finalization().unwrap();
    assert_eq!(
        finalized
            .segments()
            .iter()
            .map(|segment| segment.text())
            .collect::<Vec<_>>(),
        vec!["hello there"]
    );
    assert!(session.take_automatic_finalization().is_none());
    assert_eq!(
        session.click_dictation_button(),
        DictationButtonAction::NoOp
    );
    assert!(matches!(
        session.process_next(),
        Err(DictationSessionError::NotCapturing(CaptureState::Stopped))
    ));
}

#[test]
fn automatic_timeout_preserves_final_text_when_capture_pause_reports_an_error() {
    let backend = FakeBackend::default();
    backend
        .state
        .pause_error
        .store(CaptureStreamError::DeviceChanged as u8, Ordering::Release);
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &timeout_recognizer(), 16)
            .unwrap();
    session.start().unwrap();

    let batch = session.process_next().unwrap();
    assert_eq!(
        batch.session_event(),
        Some(RecognitionSessionEvent::AutomaticTimeout)
    );

    let finalized = session.take_automatic_finalization().unwrap();

    assert_eq!(
        finalized.capture_stop_error(),
        Some(CaptureControlError::Stream(
            CaptureStreamError::DeviceChanged
        ))
    );
    // DeviceChanged is a recoverable pause notification, not a fatal capture failure.
    assert_eq!(finalized.capture_failure_error(), None);
    assert_eq!(
        finalized
            .segments()
            .iter()
            .map(|segment| segment.text())
            .collect::<Vec<_>>(),
        vec!["hello there"]
    );
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn cancellation_after_automatic_timeout_discards_unclaimed_finalization() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &timeout_recognizer(), 16)
            .unwrap();
    session.start().unwrap();

    let batch = session.process_next().unwrap();
    assert_eq!(
        batch.session_event(),
        Some(RecognitionSessionEvent::AutomaticTimeout)
    );

    session.cancel();

    assert!(session.take_automatic_finalization().is_none());
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn automatic_timeout_is_polled_even_when_no_new_audio_is_queued() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &timeout_recognizer(), 16)
            .unwrap();
    session.start().unwrap();

    let batch = session.process_next().unwrap();

    assert_eq!(batch.input_samples(), 0);
    assert_eq!(
        batch.session_event(),
        Some(RecognitionSessionEvent::AutomaticTimeout)
    );
    assert_eq!(session.capture_state(), CaptureState::Stopped);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(
        session.take_automatic_finalization().unwrap().segments()[0].text(),
        "hello there"
    );
}

#[test]
fn phrase_results_without_terminal_timeout_keep_dictation_listening() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();
    backend.send(&[0.25; 12]);

    let batch = session.process_next().unwrap();

    assert!(batch.session_event().is_none());
    assert_eq!(session.capture_state(), CaptureState::Running);
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    assert!(backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn silence_with_no_queued_audio_keeps_dictation_listening_without_error() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();

    // Silence is a normal input condition, not a failed recognition session.
    let batch = session.process_next().unwrap();

    assert!(batch.session_event().is_none());
    assert!(batch.audio_quality_issues().is_empty());
    assert_eq!(session.queued_input_samples(), 0);
    assert_eq!(session.capture_state(), CaptureState::Running);
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    assert!(backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn recognizer_quality_warnings_do_not_stop_silent_dictation_or_raise_errors() {
    let backend = FakeBackend::default();
    let quality_recognizer = ScriptedRecognizer::new_with_audio_quality_issues(
        RecognizerCapabilities::new(
            "brightdesk.dictation-quality-test",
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
        Vec::new(),
        Vec::new(),
        vec![
            RecognitionAudioQualityIssue::BackgroundNoise,
            RecognitionAudioQualityIssue::NoMicrophoneSignal,
        ],
    );
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &quality_recognizer, 16).unwrap();
    session.start().unwrap();

    // Quality findings are hints from the local recognizer, not fatal events.
    let batch = session.process_next().unwrap();

    assert!(batch.session_event().is_none());
    assert_eq!(
        batch.audio_quality_issues(),
        &[
            RecognitionAudioQualityIssue::BackgroundNoise,
            RecognitionAudioQualityIssue::NoMicrophoneSignal,
        ]
    );
    assert_eq!(session.capture_state(), CaptureState::Running);
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    assert!(backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn changing_environment_quality_snapshots_update_and_clear_without_interrupting_dictation() {
    let backend = FakeBackend::default();
    let quality_recognizer = ScriptedRecognizer::new_with_audio_quality_snapshots(
        RecognizerCapabilities::new(
            "brightdesk.dictation-changing-environment-test",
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
        Vec::new(),
        Vec::new(),
        vec![
            Vec::new(),
            vec![RecognitionAudioQualityIssue::BackgroundNoise],
            vec![
                RecognitionAudioQualityIssue::BackgroundNoise,
                RecognitionAudioQualityIssue::InputTooLoud,
            ],
            Vec::new(),
        ],
    );
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &quality_recognizer, 16).unwrap();
    session.start().unwrap();

    // Quiet room: normal silence has no warning and does not stop listening.
    assert!(session
        .process_next()
        .unwrap()
        .audio_quality_issues()
        .is_empty());

    // Background noise appears and is reported without interrupting the session.
    assert_eq!(
        session.process_next().unwrap().audio_quality_issues(),
        &[RecognitionAudioQualityIssue::BackgroundNoise]
    );

    // The environment changes again; the latest snapshot includes the new issue.
    assert_eq!(
        session.process_next().unwrap().audio_quality_issues(),
        &[
            RecognitionAudioQualityIssue::BackgroundNoise,
            RecognitionAudioQualityIssue::InputTooLoud,
        ]
    );

    // The environment becomes quiet again; an empty snapshot clears old hints.
    assert!(session
        .process_next()
        .unwrap()
        .audio_quality_issues()
        .is_empty());
    assert_eq!(session.capture_state(), CaptureState::Running);
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    assert!(backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn explicit_off_mode_bypasses_noise_processing_and_keeps_immediate_chunk_delivery() {
    let backend = FakeBackend::default();
    let mut session = DictationSession::open_with_noise_processing_mode(
        &backend,
        config(),
        64,
        request(),
        &recognizer(),
        16,
        brightdesk_voice_audio::noise::NoiseProcessingMode::Off,
    )
    .unwrap();

    assert!(!session.noise_processing_active());
    session.start().unwrap();
    backend.send(&[0.25; 12]);

    let batch = session.process_next().unwrap();

    assert_eq!(batch.input_samples(), 12);
    assert_eq!(batch.output_samples(), 12);
    assert_eq!(batch.segments()[0].text(), "hello");
    assert_eq!(session.capture_state(), CaptureState::Running);
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    session.finish().unwrap();
}
#[test]
fn opens_paused_starts_capture_processes_and_finishes_in_safe_order() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 256, request(), &recognizer(), 160).unwrap();

    assert_eq!(session.capture_state(), CaptureState::Prepared);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(session.noise_processing_active());
    assert!(!backend.state.playing.load(Ordering::Acquire));

    assert_eq!(
        session.click_dictation_button(),
        DictationButtonAction::Start
    );
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Starting
    );
    assert_eq!(
        session.click_dictation_button(),
        DictationButtonAction::NoOp
    );

    session.start().unwrap();
    assert_eq!(session.capture_state(), CaptureState::Running);
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    assert!(backend.state.playing.load(Ordering::Acquire));

    backend.send(&[0.25; 160]);
    let partial = session.process_next().unwrap();
    assert_eq!(partial.output_samples(), 160);
    assert_eq!(partial.segments()[0].text(), "hello");

    assert_eq!(
        session.click_dictation_button(),
        DictationButtonAction::Stop
    );
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Stopping
    );
    let finalized = session.finish().unwrap();
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(finalized.capture_stop_error(), None);
    assert_eq!(finalized.segments()[0].text(), "hello there");
    assert_eq!(session.capture_state(), CaptureState::Stopped);
    assert!(matches!(
        session.finish(),
        Err(DictationSessionError::NotCapturing(CaptureState::Stopped))
    ));
}

#[test]
fn refuses_to_process_audio_before_capture_starts() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();

    assert!(matches!(
        session.process_next(),
        Err(DictationSessionError::NotCapturing(CaptureState::Prepared))
    ));
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn cancellation_stops_capture_before_clearing_queued_audio() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();
    backend.send(&[0.5; 12]);

    assert_eq!(session.queued_input_samples(), 12);
    session.cancel();

    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(session.capture_state(), CaptureState::Cancelled);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert_eq!(session.queued_input_samples(), 0);
    assert!(matches!(
        session.process_next(),
        Err(DictationSessionError::NotCapturing(CaptureState::Cancelled))
    ));
    assert!(matches!(
        session.finish(),
        Err(DictationSessionError::NotCapturing(CaptureState::Cancelled))
    ));
}

#[test]
fn failed_capture_start_cancels_the_prepared_recognizer_session() {
    let backend = FakeBackend::default();
    backend
        .state
        .play_error
        .store(CaptureStreamError::DeviceBusy as u8, Ordering::Release);

    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();

    assert!(matches!(
        session.start(),
        Err(DictationSessionError::CaptureControl(
            CaptureControlError::Stream(CaptureStreamError::DeviceBusy)
        ))
    ));
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(session.worker_is_closed());
    assert!(matches!(
        session.finish(),
        Err(DictationSessionError::NotCapturing(CaptureState::Failed))
    ));
}

#[test]
fn rejects_unsupported_recognition_request_before_capture_can_start() {
    let backend = FakeBackend::default();
    let unsupported = RecognitionRequest::new(
        AudioFormat::new(44_100, 1, PcmSampleFormat::F32).unwrap(),
        RecognitionMode::Streaming,
        LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
        Confidence::from_basis_points(8_000).unwrap(),
        false,
    );

    assert!(matches!(
        DictationSession::open(&backend, config(), 64, unsupported, &recognizer(), 16,),
        Err(DictationSessionError::Worker(
            brightdesk_voice_audio::worker::RecognitionWorkerError::Recognition(
                brightdesk_voice_core::RecognitionError::UnsupportedSampleRate
            )
        ))
    ));
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn fatal_capture_error_releases_stream_and_clears_pending_audio() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();
    backend.send(&[0.5; 12]);
    session
        .capture_health()
        .report_stream_error(CaptureStreamError::DeviceNotAvailable);

    assert_eq!(
        session.click_dictation_button(),
        DictationButtonAction::NoOp
    );
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(matches!(
        session.process_next(),
        Err(DictationSessionError::NotCapturing(CaptureState::Failed))
    ));
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(session.worker_is_closed());
    assert_eq!(session.queued_input_samples(), 0);
}

#[test]
fn returns_transcript_even_when_capture_pause_reports_an_error() {
    let backend = FakeBackend::default();
    backend
        .state
        .pause_error
        .store(CaptureStreamError::DeviceChanged as u8, Ordering::Release);
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();
    backend.send(&[0.5; 12]);

    let finalized = session.finish().unwrap();

    assert_eq!(
        finalized.capture_stop_error(),
        Some(CaptureControlError::Stream(
            CaptureStreamError::DeviceChanged
        ))
    );
    assert_eq!(finalized.segments()[0].text(), "hello");
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn finalization_reports_fatal_pause_failure_and_preserves_transcript() {
    let backend = FakeBackend::default();
    backend.state.pause_error.store(
        CaptureStreamError::PermissionDenied as u8,
        Ordering::Release,
    );
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();
    backend.send(&[0.25; 12]);

    let finalized = session.finish().unwrap();

    assert_eq!(
        finalized.capture_stop_error(),
        Some(CaptureControlError::Stream(
            CaptureStreamError::PermissionDenied
        ))
    );
    assert_eq!(
        finalized.capture_failure_error(),
        Some(CaptureStreamError::PermissionDenied)
    );
    assert_eq!(session.capture_state(), CaptureState::Failed);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(
        finalized
            .segments()
            .iter()
            .map(|segment| segment.text())
            .collect::<Vec<_>>(),
        vec!["hello", "hello there"]
    );
}

#[test]
fn duplicate_start_does_not_cancel_an_active_dictation_session() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();

    assert!(matches!(
        session.start(),
        Err(DictationSessionError::CaptureControl(
            CaptureControlError::InvalidState(CaptureState::Running)
        ))
    ));
    assert!(backend.state.playing.load(Ordering::Acquire));
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    assert!(!session.worker_is_closed());

    backend.send(&[0.25; 12]);
    assert!(session.process_next().is_ok());
    assert!(session.finish().is_ok());
}

#[test]
fn finish_before_capture_starts_is_rejected_without_closing_the_session() {
    let backend = FakeBackend::default();
    let recognizer = recognizer();
    let mut session =
        DictationSession::open(&backend, config(), 256, request(), &recognizer, 160).unwrap();

    assert!(matches!(
        session.finish(),
        Err(DictationSessionError::NotCapturing(CaptureState::Prepared))
    ));
    assert_eq!(session.capture_state(), CaptureState::Prepared);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert!(!session.worker_is_closed());
    assert!(!backend.state.playing.load(Ordering::Acquire));

    // A rejected premature finish must leave the same prepared session usable.
    session.start().unwrap();
    assert_eq!(session.capture_state(), CaptureState::Running);
    assert_eq!(
        session.dictation_button_state(),
        DictationButtonState::Listening
    );
    assert!(backend.state.playing.load(Ordering::Acquire));

    backend.send(&[0.25; 160]);
    let partial = session.process_next().unwrap();
    assert_eq!(partial.output_samples(), 160);
    assert_eq!(partial.segments()[0].text(), "hello");

    let finalized = session.finish().unwrap();
    assert_eq!(session.capture_state(), CaptureState::Stopped);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert_eq!(finalized.segments()[0].text(), "hello there");
    assert!(!backend.state.playing.load(Ordering::Acquire));
}

#[test]
fn finish_after_fatal_capture_error_drains_already_captured_audio() {
    let backend = FakeBackend::default();
    let mut session =
        DictationSession::open(&backend, config(), 64, request(), &recognizer(), 16).unwrap();
    session.start().unwrap();
    backend.send(&[0.25; 12]);
    session
        .capture_health()
        .report_stream_error(CaptureStreamError::DeviceNotAvailable);

    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    let finalized = session.finish().unwrap();

    assert!(!backend.state.playing.load(Ordering::Acquire));
    assert_eq!(session.capture_state(), CaptureState::Failed);
    assert_eq!(session.dictation_button_state(), DictationButtonState::Off);
    assert_eq!(session.queued_input_samples(), 0);
    assert!(session.worker_is_closed());
    assert_eq!(finalized.capture_stop_error(), None);
    assert_eq!(
        finalized.capture_failure_error(),
        Some(CaptureStreamError::DeviceNotAvailable)
    );
    assert_eq!(
        finalized
            .segments()
            .iter()
            .map(|segment| segment.text())
            .collect::<Vec<_>>(),
        vec!["hello", "hello there"]
    );
}
