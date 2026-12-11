use brightdesk_voice_audio::noise::{
    NoiseProcessingError, NoiseProcessingMode, NoiseProcessor, NOISE_FRAME_SAMPLES,
};

#[test]
fn off_mode_is_exact_passthrough() {
    let input = [0.0, 0.25, -0.5, 0.75, -1.0];
    let mut output = [99.0; 5];
    let mut processor = NoiseProcessor::new(NoiseProcessingMode::Off, 48_000).unwrap();

    let count = processor.process(&input, &mut output).unwrap();

    assert_eq!(count, input.len());
    assert_eq!(output, input);
    assert_eq!(processor.finish(&mut output).unwrap(), 0);
}

#[test]
fn automatic_mode_requires_the_documented_sixteen_kilohertz_frame_format() {
    assert!(matches!(
        NoiseProcessor::new(NoiseProcessingMode::Automatic, 48_000),
        Err(NoiseProcessingError::UnsupportedSampleRate { sample_rate_hz: 48_000 })
    ));
}

#[test]
fn automatic_mode_preserves_sample_count_across_arbitrary_chunk_boundaries() {
    let chunks = [
        vec![0.0_f32; 37],
        vec![0.05_f32; 91],
        vec![0.0_f32; NOISE_FRAME_SAMPLES * 3 + 19],
    ];
    let expected_samples: usize = chunks.iter().map(Vec::len).sum();
    let mut processor = NoiseProcessor::new(NoiseProcessingMode::Automatic, 16_000).unwrap();
    let mut output = vec![0.0_f32; NOISE_FRAME_SAMPLES * 4 + NOISE_FRAME_SAMPLES];
    let mut produced = Vec::new();

    for chunk in &chunks {
        let count = processor.process(chunk, &mut output).unwrap();
        produced.extend_from_slice(&output[..count]);
    }
    let tail = processor.finish(&mut output).unwrap();
    produced.extend_from_slice(&output[..tail]);

    assert_eq!(produced.len(), expected_samples);
    assert!(produced.iter().all(|sample| sample.is_finite()));
}

#[test]
fn automatic_mode_keeps_quiet_silence_silent() {
    let input = [0.0_f32; NOISE_FRAME_SAMPLES * 4];
    let mut output = [1.0_f32; NOISE_FRAME_SAMPLES * 4 + NOISE_FRAME_SAMPLES];
    let mut processor = NoiseProcessor::new(NoiseProcessingMode::Automatic, 16_000).unwrap();

    let count = processor.process(&input, &mut output).unwrap();
    let tail = processor.finish(&mut output).unwrap();

    assert_eq!(count + tail, input.len());
    assert!(output[..count + tail].iter().all(|sample| *sample == 0.0));
}

#[test]
fn invalid_input_and_small_output_leave_the_processor_retryable() {
    let mut processor = NoiseProcessor::new(NoiseProcessingMode::Automatic, 16_000).unwrap();
    let input = [0.1_f32; NOISE_FRAME_SAMPLES];
    let mut too_small = [0.0_f32; NOISE_FRAME_SAMPLES - 1];

    assert!(matches!(
        processor.process(&input, &mut too_small),
        Err(NoiseProcessingError::OutputBufferTooSmall { .. })
    ));

    let mut output = [0.0_f32; NOISE_FRAME_SAMPLES];
    assert_eq!(processor.process(&input, &mut output).unwrap(), NOISE_FRAME_SAMPLES);

    let bad_input = [f32::NAN; NOISE_FRAME_SAMPLES];
    assert!(matches!(
        processor.process(&bad_input, &mut output),
        Err(NoiseProcessingError::NonFiniteInput { .. })
    ));
}
