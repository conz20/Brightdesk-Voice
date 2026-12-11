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
        Err(NoiseProcessingError::UnsupportedSampleRate {
            sample_rate_hz: 48_000
        })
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
fn automatic_mode_reduces_stationary_background_noise_without_changing_duration() {
    let mut processor = NoiseProcessor::new(NoiseProcessingMode::Automatic, 16_000).unwrap();
    let mut input_energy = 0.0_f64;
    let mut output_energy = 0.0_f64;
    let mut input_frame = [0.0_f32; NOISE_FRAME_SAMPLES];
    let mut output_frame = [0.0_f32; NOISE_FRAME_SAMPLES];

    // Deterministic multi-tone noise avoids random test data while exercising
    // the estimator over a sustained changing waveform.
    for frame_index in 0..500 {
        for (sample_index, sample) in input_frame.iter_mut().enumerate() {
            let t = (frame_index * NOISE_FRAME_SAMPLES + sample_index) as f32;
            *sample =
                ((t * 0.073).sin() * 100.0 + (t * 0.137).sin() * 50.0 + (t * 0.291).sin() * 25.0)
                    / 32_768.0;
            input_energy += f64::from(*sample) * f64::from(*sample);
        }

        let written = processor.process(&input_frame, &mut output_frame).unwrap();
        assert_eq!(written, NOISE_FRAME_SAMPLES);
        for sample in &output_frame[..written] {
            assert!(sample.is_finite());
            assert!(sample.abs() <= 1.0);
            output_energy += f64::from(*sample) * f64::from(*sample);
        }
    }

    assert_eq!(processor.finish(&mut output_frame).unwrap(), 0);
    let energy_ratio = output_energy / input_energy;
    assert!(
        energy_ratio < 0.99,
        "automatic noise suppression should measurably reduce stationary noise; energy ratio={energy_ratio}"
    );
}

#[test]
fn automatic_mode_keeps_one_processor_across_quiet_noise_and_quiet_transitions() {
    let mut processor = NoiseProcessor::new(NoiseProcessingMode::Automatic, 16_000).unwrap();
    let mut input = [0.0_f32; NOISE_FRAME_SAMPLES];
    let mut output = [0.0_f32; NOISE_FRAME_SAMPLES];
    let mut total_output = 0_usize;

    // Quiet start: the processor must accept and preserve the frame count.
    for _ in 0..8 {
        input.fill(0.0);
        total_output += processor.process(&input, &mut output).unwrap();
        assert!(output.iter().all(|sample| sample.is_finite()));
    }

    // The surroundings become noisy; the same persistent estimator continues.
    for frame_index in 0..120 {
        for (sample_index, sample) in input.iter_mut().enumerate() {
            let t = (frame_index * NOISE_FRAME_SAMPLES + sample_index) as f32;
            *sample = ((t * 0.073).sin() * 80.0 + (t * 0.137).sin() * 35.0) / 32_768.0;
        }
        total_output += processor.process(&input, &mut output).unwrap();
        assert!(output.iter().all(|sample| sample.is_finite()));
        assert!(output.iter().all(|sample| sample.abs() <= 1.0));
    }

    // The room quietens again; continue with the same processor, no reset/reopen.
    for _ in 0..8 {
        input.fill(0.0);
        total_output += processor.process(&input, &mut output).unwrap();
        assert!(output.iter().all(|sample| sample.is_finite()));
    }

    total_output += processor.finish(&mut output).unwrap();
    assert_eq!(total_output, (8 + 120 + 8) * NOISE_FRAME_SAMPLES);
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
    assert_eq!(
        processor.process(&input, &mut output).unwrap(),
        NOISE_FRAME_SAMPLES
    );

    let bad_input = [f32::NAN; NOISE_FRAME_SAMPLES];
    assert!(matches!(
        processor.process(&bad_input, &mut output),
        Err(NoiseProcessingError::NonFiniteInput { .. })
    ));
}
