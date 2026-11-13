use brightdesk_voice_audio::{
    spsc::SpscSampleBuffer,
    worker::{RecognitionWorker, RecognitionWorkerError},
};
use brightdesk_voice_core::{
    testing::NoopRecognizer, AudioFormat, Confidence, LanguageSelection, LanguageTag,
    PcmSampleFormat, RecognitionMode, RecognitionRequest, RecognizerCapabilities,
};

fn recognizer() -> NoopRecognizer {
    let capabilities = RecognizerCapabilities::new(
        "brightdesk.noop-worker-test",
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
    NoopRecognizer::new(capabilities)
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

fn run_pipeline(max_input_chunk_samples: usize) -> u64 {
    let recognizer = recognizer();
    let (mut producer, consumer) = SpscSampleBuffer::new(64).unwrap().split();
    let samples: Vec<f32> = (0..24).map(|value| value as f32 / 24.0).collect();
    producer.try_push(&samples).unwrap();

    let mut worker = RecognitionWorker::new(
        consumer,
        48_000,
        request(),
        &recognizer,
        max_input_chunk_samples,
    )
    .unwrap();

    loop {
        let batch = worker.process_next().unwrap();
        if batch.input_samples() == 0 {
            break;
        }
    }
    worker.finish().unwrap();
    recognizer.stats().frames_received()
}

#[test]
fn drains_audio_from_the_spsc_ring_and_resamples_before_recognition() {
    let recognizer = recognizer();
    let (mut producer, consumer) = SpscSampleBuffer::new(64).unwrap().split();
    let samples: Vec<f32> = (0..24).map(|value| value as f32 / 24.0).collect();
    producer.try_push(&samples).unwrap();

    let mut worker = RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 24).unwrap();
    let batch = worker.process_next().unwrap();

    assert_eq!(batch.input_samples(), 24);
    assert!(batch.output_samples() > 0);
    assert!(batch.segments().is_empty());
    assert_eq!(recognizer.stats().frames_received(), batch.output_samples() as u64);

    worker.finish().unwrap();
    assert_eq!(recognizer.stats().sessions_finished(), 1);
    assert_eq!(recognizer.stats().sessions_cancelled(), 0);
}

#[test]
fn resampler_phase_is_continuous_across_worker_chunk_boundaries() {
    assert_eq!(run_pipeline(24), run_pipeline(5));
}

#[test]
fn finish_drains_queued_audio_before_finalizing_the_recognizer() {
    let recognizer = recognizer();
    let (mut producer, consumer) = SpscSampleBuffer::new(64).unwrap().split();
    producer.try_push(&[0.1; 24]).unwrap();

    let mut worker = RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 8).unwrap();
    let segments = worker.finish().unwrap();

    assert!(segments.is_empty());
    assert!(recognizer.stats().frames_received() > 0);
    assert_eq!(recognizer.stats().sessions_finished(), 1);
    assert_eq!(recognizer.stats().sessions_cancelled(), 0);
}

#[test]
fn empty_poll_does_not_send_empty_audio_to_the_recognizer() {
    let recognizer = recognizer();
    let (_producer, consumer) = SpscSampleBuffer::new(64).unwrap().split();
    let mut worker = RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 8).unwrap();

    let batch = worker.process_next().unwrap();

    assert_eq!(batch.input_samples(), 0);
    assert_eq!(batch.output_samples(), 0);
    assert!(batch.segments().is_empty());
    assert_eq!(recognizer.stats().chunks_received(), 0);
}

#[test]
fn zero_chunk_capacity_is_rejected_before_starting_a_recognizer_session() {
    let recognizer = recognizer();
    let (_producer, consumer) = SpscSampleBuffer::new(64).unwrap().split();

    assert!(matches!(
        RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 0),
        Err(RecognitionWorkerError::InvalidChunkCapacity)
    ));
    assert_eq!(recognizer.stats().sessions_started(), 0);
}

#[test]
fn cancellation_is_terminal_and_drop_does_not_cancel_twice() {
    let recognizer = recognizer();
    let (_producer, consumer) = SpscSampleBuffer::new(64).unwrap().split();
    let mut worker = RecognitionWorker::new(consumer, 48_000, request(), &recognizer, 8).unwrap();

    worker.cancel();
    assert!(matches!(
        worker.process_next(),
        Err(RecognitionWorkerError::SessionClosed)
    ));
    drop(worker);

    assert_eq!(recognizer.stats().sessions_cancelled(), 1);
    assert_eq!(recognizer.stats().sessions_finished(), 0);
}

#[test]
fn preserves_partial_and_final_transcripts_without_rewriting_native_scripts() {
    use brightdesk_voice_core::{
        testing::ScriptedRecognizer, SegmentFinality, TranscriptSegment,
    };

    let capabilities = RecognizerCapabilities::new(
        "brightdesk.scripted-worker-test",
        "test-only",
        vec![
            LanguageTag::parse("en-AU").unwrap(),
            LanguageTag::parse("hi").unwrap(),
            LanguageTag::parse("ar").unwrap(),
            LanguageTag::parse("ja").unwrap(),
        ],
        vec![RecognitionMode::Streaming],
        vec![PcmSampleFormat::F32],
        vec![16_000],
        vec![1],
        true,
        true,
        true,
    )
    .unwrap();

    let partial_hindi = TranscriptSegment::try_new(
        1,
        "नमस्ते",
        Some(LanguageTag::parse("hi").unwrap()),
        SegmentFinality::Partial,
        Some(0),
        Some(120),
    )
    .unwrap();
    let partial_arabic = TranscriptSegment::try_new(
        2,
        "مرحبًا",
        Some(LanguageTag::parse("ar").unwrap()),
        SegmentFinality::Partial,
        Some(120),
        Some(240),
    )
    .unwrap();
    let final_segment = TranscriptSegment::try_new(
        3,
        "こんにちは世界",
        Some(LanguageTag::parse("ja").unwrap()),
        SegmentFinality::Final,
        Some(240),
        Some(520),
    )
    .unwrap();
    let code_switch_request = RecognitionRequest::new(
        AudioFormat::new(16_000, 1, PcmSampleFormat::F32).unwrap(),
        RecognitionMode::Streaming,
        LanguageSelection::Selected(LanguageTag::parse("en-AU").unwrap()),
        Confidence::from_basis_points(8_000).unwrap(),
        true,
    );

    let recognizer = ScriptedRecognizer::new(
        capabilities,
        vec![partial_hindi.clone(), partial_arabic.clone()],
        vec![final_segment.clone()],
    );
    let (mut producer, consumer) = SpscSampleBuffer::new(32).unwrap().split();
    producer.try_push(&[0.25; 12]).unwrap();

    let mut worker = RecognitionWorker::new(
        consumer,
        16_000,
        code_switch_request,
        &recognizer,
        12,
    )
    .unwrap();

    let batch = worker.process_next().unwrap();
    assert_eq!(batch.segments(), &[partial_hindi, partial_arabic]);
    assert_eq!(worker.finish().unwrap(), vec![final_segment]);
}
