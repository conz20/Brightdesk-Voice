use brightdesk_voice_audio::resample::{LinearResampler, ResampleError};

#[test]
fn equal_sample_rates_preserve_input_samples_exactly() {
    let mut resampler = LinearResampler::new(48_000, 48_000).unwrap();
    let input = [0.0, 0.25, -0.5, 1.0];
    let mut output = [0.0; 4];

    assert_eq!(resampler.required_output_samples(input.len()), Ok(4));
    assert_eq!(resampler.process(&input, &mut output), Ok(4));
    assert_eq!(output, input);
}

#[test]
fn downsampling_three_to_one_keeps_the_correct_time_positions() {
    let mut resampler = LinearResampler::new(48_000, 16_000).unwrap();
    let input = [0.0, 0.5, -0.5, 1.0, 0.25, 0.75, -1.0];
    let mut output = [0.0; 3];

    assert_eq!(resampler.required_output_samples(input.len()), Ok(3));
    assert_eq!(resampler.process(&input, &mut output), Ok(3));
    assert_eq!(output, [0.0, 1.0, -1.0]);
}

#[test]
fn upsampling_two_to_four_interpolates_between_input_samples() {
    let mut resampler = LinearResampler::new(2, 4).unwrap();
    let input = [0.0, 1.0];
    let mut output = [0.0; 3];

    assert_eq!(resampler.required_output_samples(input.len()), Ok(3));
    assert_eq!(resampler.process(&input, &mut output), Ok(3));
    assert_eq!(output, [0.0, 0.5, 1.0]);
}

#[test]
fn fractional_ratio_uses_linear_interpolation_without_output_drift() {
    let mut resampler = LinearResampler::new(44_100, 48_000).unwrap();
    let input: Vec<f32> = (0..441).map(|value| value as f32).collect();
    let mut output = vec![0.0; 480];

    assert_eq!(resampler.required_output_samples(input.len()), Ok(480));
    assert_eq!(resampler.process(&input, &mut output), Ok(480));
    assert!(output.iter().all(|sample| sample.is_finite()));
    assert!((output[0] - 0.0).abs() < 0.000001);
    assert!((output[479] - 440.0).abs() < 0.0001);
}

#[test]
fn output_is_identical_when_the_same_stream_is_split_across_chunks() {
    let all_input = [0.0, 0.25, 0.5, 0.75, 1.0];
    let mut whole_resampler = LinearResampler::new(2, 4).unwrap();
    let mut whole_output = [0.0; 9];
    assert_eq!(
        whole_resampler.process(&all_input, &mut whole_output),
        Ok(9)
    );

    let mut chunked_resampler = LinearResampler::new(2, 4).unwrap();
    let mut chunked_output = [0.0; 9];
    let first = chunked_resampler.required_output_samples(2).unwrap();
    assert_eq!(
        chunked_resampler.process(&all_input[..2], &mut chunked_output[..first]),
        Ok(first)
    );
    let second = chunked_resampler.required_output_samples(3).unwrap();
    assert_eq!(
        chunked_resampler.process(&all_input[2..], &mut chunked_output[first..first + second]),
        Ok(second)
    );

    assert_eq!(first + second, 9);
    assert_eq!(chunked_output, whole_output);
}

#[test]
fn insufficient_output_capacity_does_not_change_resampler_state() {
    let mut resampler = LinearResampler::new(2, 4).unwrap();
    let input = [0.0, 1.0];
    let mut too_small = [0.0; 2];

    assert_eq!(
        resampler.process(&input, &mut too_small),
        Err(ResampleError::OutputBufferTooSmall {
            required: 3,
            available: 2,
        })
    );

    let mut complete = [0.0; 3];
    assert_eq!(resampler.process(&input, &mut complete), Ok(3));
    assert_eq!(complete, [0.0, 0.5, 1.0]);
}

#[test]
fn non_finite_input_is_rejected_without_advancing_stream_state() {
    let mut resampler = LinearResampler::new(2, 4).unwrap();
    let invalid = [0.0, f32::NAN];
    let mut output = [0.0; 3];

    assert_eq!(
        resampler.process(&invalid, &mut output),
        Err(ResampleError::NonFiniteInput { index: 1 })
    );

    let valid = [0.0, 1.0];
    assert_eq!(resampler.process(&valid, &mut output), Ok(3));
    assert_eq!(output, [0.0, 0.5, 1.0]);
}

#[test]
fn empty_chunks_produce_nothing_and_preserve_state() {
    let mut resampler = LinearResampler::new(16_000, 48_000).unwrap();
    let mut output = [0.0; 4];

    assert_eq!(resampler.process(&[], &mut output), Ok(0));
    assert_eq!(resampler.required_output_samples(0), Ok(0));
    assert_eq!(resampler.process(&[0.5], &mut output), Ok(1));
    assert_eq!(output[0], 0.5);
}

#[test]
fn reset_starts_a_new_stream_without_carrying_the_previous_sample() {
    let mut resampler = LinearResampler::new(2, 4).unwrap();
    let mut first_output = [0.0; 3];
    assert_eq!(resampler.process(&[0.0, 1.0], &mut first_output), Ok(3));

    resampler.reset();
    let mut second_output = [0.0; 3];
    assert_eq!(resampler.process(&[0.75, 0.25], &mut second_output), Ok(3));
    assert_eq!(second_output, [0.75, 0.5, 0.25]);
}

#[test]
fn zero_input_or_output_sample_rate_is_rejected() {
    assert_eq!(
        LinearResampler::new(0, 16_000),
        Err(ResampleError::InvalidSampleRate)
    );
    assert_eq!(
        LinearResampler::new(16_000, 0),
        Err(ResampleError::InvalidSampleRate)
    );
}

#[test]
fn output_size_calculation_detects_integer_overflow() {
    let mut resampler = LinearResampler::new(1, u32::MAX).unwrap();
    assert_eq!(
        resampler.required_output_samples(usize::MAX),
        Err(ResampleError::OutputCountOverflow)
    );
}
