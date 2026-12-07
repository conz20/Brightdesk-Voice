use brightdesk_voice_core::{
    testing::NoopRecognizer, AudioChunk, AudioFormat, LanguageSelection, LanguageTag,
    LocalRecognitionSession, LocalRecognizer, PcmSampleFormat, PcmSamples, RecognitionError,
    RecognitionMode, RecognitionRequest, RecognizerCapabilities,
};

fn test_capabilities() -> RecognizerCapabilities {
    RecognizerCapabilities::new(
        "brightdesk.noop-test",
        "test-only",
        vec![
            LanguageTag::parse("en-AU").unwrap(),
            LanguageTag::parse("fr-FR").unwrap(),
        ],
        vec![RecognitionMode::Streaming, RecognitionMode::Utterance],
        vec![PcmSampleFormat::F32, PcmSampleFormat::I16],
        vec![16_000, 48_000],
        vec![1, 2],
        true,
        false,
        true,
    )
    .unwrap()
}

fn request() -> RecognitionRequest {
    RecognitionRequest::new(
        AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
        RecognitionMode::Streaming,
        LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
        brightdesk_voice_core::Confidence::from_basis_points(8_000).unwrap(),
        false,
    )
}

#[test]
fn exposes_backend_capabilities_through_the_public_recognizer_trait() {
    let recognizer = NoopRecognizer::new(test_capabilities());

    assert_eq!(
        LocalRecognizer::capabilities(&recognizer).model_id(),
        "brightdesk.noop-test"
    );
}

#[test]
fn starts_a_test_session_without_loading_a_model_or_emitting_text() {
    let recognizer = NoopRecognizer::new(test_capabilities());
    let session = recognizer.start_session(request()).unwrap();

    assert_eq!(recognizer.stats().sessions_started(), 1);
    assert_eq!(recognizer.stats().chunks_received(), 0);
    drop(session);
    assert_eq!(recognizer.stats().sessions_cancelled(), 1);
}

#[test]
fn consumes_audio_as_bounded_frame_counts_without_retaining_samples() {
    let recognizer = NoopRecognizer::new(test_capabilities());
    let mut session = recognizer.start_session(request()).unwrap();
    let format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
    let samples = [0.1_f32, -0.2, 0.3, -0.4, 0.5, -0.6];

    let output = session
        .push_audio(AudioChunk::new(format, PcmSamples::F32(&samples)).unwrap())
        .unwrap();

    assert!(output.is_empty());
    assert_eq!(recognizer.stats().chunks_received(), 1);
    assert_eq!(recognizer.stats().frames_received(), 6);
}

#[test]
fn finish_closes_the_session_and_returns_no_transcript() {
    let recognizer = NoopRecognizer::new(test_capabilities());
    let mut session = recognizer.start_session(request()).unwrap();

    let output = session.finish().unwrap();

    assert!(output.is_empty());
    assert_eq!(recognizer.stats().sessions_finished(), 1);
    assert!(matches!(
        session.finish(),
        Err(RecognitionError::SessionClosed)
    ));
}

#[test]
fn cancellation_is_idempotent_and_discards_later_audio() {
    let recognizer = NoopRecognizer::new(test_capabilities());
    let mut session = recognizer.start_session(request()).unwrap();
    session.cancel();
    session.cancel();

    let format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
    let chunk = AudioChunk::new(format, PcmSamples::F32(&[0.1, 0.2])).unwrap();

    assert!(matches!(
        session.push_audio(chunk),
        Err(RecognitionError::Cancelled)
    ));
    assert_eq!(recognizer.stats().sessions_cancelled(), 1);
    assert_eq!(recognizer.stats().chunks_received(), 0);
}

#[test]
fn rejects_unsupported_languages_before_starting_a_test_session() {
    let recognizer = NoopRecognizer::new(test_capabilities());
    let invalid_request = RecognitionRequest::new(
        AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
        RecognitionMode::Streaming,
        LanguageSelection::Selected(LanguageTag::parse("ar").unwrap()),
        brightdesk_voice_core::Confidence::from_basis_points(8_000).unwrap(),
        false,
    );

    let result = recognizer.start_session(invalid_request);

    assert!(matches!(result, Err(RecognitionError::UnsupportedLanguage)));
    assert_eq!(recognizer.stats().sessions_started(), 0);
}

#[test]
fn rejects_changed_audio_format_before_the_noop_session_consumes_it() {
    let recognizer = NoopRecognizer::new(test_capabilities());
    let mut session = recognizer.start_session(request()).unwrap();
    let changed_format = AudioFormat::new(48_000, 1, PcmSampleFormat::I16).unwrap();
    let chunk = AudioChunk::new(changed_format, PcmSamples::I16(&[1, 2])).unwrap();

    assert!(matches!(
        session.push_audio(chunk),
        Err(RecognitionError::AudioFormatMismatch)
    ));
    assert_eq!(recognizer.stats().chunks_received(), 0);
    assert_eq!(recognizer.stats().frames_received(), 0);
}

#[test]
fn reports_counts_only_and_never_exposes_audio_or_transcript_storage() {
    let recognizer = NoopRecognizer::new(test_capabilities());
    let mut session = recognizer.start_session(request()).unwrap();
    let format = AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap();
    let chunk = AudioChunk::new(format, PcmSamples::F32(&[0.25, 0.5, 0.75])).unwrap();

    assert!(session.push_audio(chunk).unwrap().is_empty());
    let stats = recognizer.stats();

    assert_eq!(stats.sessions_started(), 1);
    assert_eq!(stats.chunks_received(), 1);
    assert_eq!(stats.frames_received(), 3);
    assert_eq!(stats.sessions_finished(), 0);
    assert_eq!(stats.sessions_cancelled(), 0);
}
