use brightdesk_voice_audio::resample::{LinearResampler, ResampleError};

fn downsampled_tone(frequency_hz: f32) -> Vec<f32> {
    let input: Vec<f32> = (0..4_800)
        .map(|index| {
            let time = index as f32 / 48_000.0;
            (std::f32::consts::TAU * frequency_hz * time).sin()
        })
        .collect();

    let mut resampler = LinearResampler::new(48_000, 16_000).unwrap();
    let required = resampler.required_output_samples(input.len()).unwrap();
    let mut output = vec![0.0; required];
    let produced = resampler.process(&input, &mut output).unwrap();
    output.truncate(produced);
    output
}

fn rms(samples: &[f32]) -> f64 {
    (samples
        .iter()
        .map(|sample| f64::from(*sample) * f64::from(*sample))
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt()
}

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
fn downsampling_three_to_one_filters_before_producing_the_expected_sample_count() {
    let mut resampler = LinearResampler::new(48_000, 16_000).unwrap();
    let input = [0.0, 0.5, -0.5, 1.0, 0.25, 0.75, -1.0];
    let mut output = [0.0; 3];

    assert_eq!(resampler.required_output_samples(input.len()), Ok(3));
    assert_eq!(resampler.process(&input, &mut output), Ok(3));
    assert!(output.iter().all(|sample| sample.is_finite()));
    assert!((output[0] - 0.0).abs() < 0.000_001);
    assert!((output[1] - 0.008_826_833).abs() < 0.000_01);
    assert!((output[2] - 0.124_206_746).abs() < 0.000_01);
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

    assert_eq!(resampler.required_output_samples(input.len()), Ok(479));
    assert_eq!(resampler.process(&input, &mut output), Ok(479));
    assert_eq!(resampler.required_finish_samples(), Ok(1));
    assert_eq!(resampler.finish(&mut output[479..]), Ok(1));
    assert!(output.iter().all(|sample| sample.is_finite()));
    assert!((output[0] - 0.0).abs() < 0.000001);
    assert!((output[478] - 439.1625).abs() < 0.0001);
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

#[test]
fn finish_extends_the_last_sample_to_complete_the_stream_duration() {
    let mut resampler = LinearResampler::new(44_100, 48_000).unwrap();
    let input: Vec<f32> = (0..441).map(|value| value as f32).collect();
    let mut output = vec![0.0; 480];

    let produced = resampler.required_output_samples(input.len()).unwrap();
    assert_eq!(
        resampler.process(&input, &mut output[..produced]),
        Ok(produced)
    );
    assert_eq!(resampler.required_finish_samples(), Ok(1));
    assert_eq!(resampler.finish(&mut output[produced..]), Ok(1));
    assert_eq!(produced + 1, 480);
    assert_eq!(output[479], 440.0);
}

#[test]
fn finish_on_empty_stream_is_safe_and_marks_stream_finished() {
    let mut resampler = LinearResampler::new(16_000, 48_000).unwrap();
    let mut output = [0.0; 2];

    assert_eq!(resampler.required_finish_samples(), Ok(0));
    assert_eq!(resampler.finish(&mut output), Ok(0));
    assert!(resampler.is_finished());
    assert_eq!(
        resampler.process(&[0.25], &mut output),
        Err(ResampleError::StreamFinished)
    );
}

#[test]
fn insufficient_finish_capacity_does_not_finish_the_stream() {
    let mut resampler = LinearResampler::new(44_100, 48_000).unwrap();
    let input: Vec<f32> = (0..441).map(|value| value as f32).collect();
    let mut output = vec![0.0; 479];

    assert_eq!(resampler.process(&input, &mut output), Ok(479));
    assert_eq!(
        resampler.finish(&mut []),
        Err(ResampleError::OutputBufferTooSmall {
            required: 1,
            available: 0,
        })
    );
    assert!(!resampler.is_finished());
    let mut last = [0.0; 1];
    assert_eq!(resampler.finish(&mut last), Ok(1));
    assert_eq!(last[0], 440.0);
}

#[test]
fn a_finished_stream_cannot_be_resumed_without_reset() {
    let mut resampler = LinearResampler::new(48_000, 48_000).unwrap();
    let mut output = [0.0; 1];

    assert_eq!(resampler.process(&[0.25], &mut output), Ok(1));
    assert_eq!(resampler.finish(&mut []), Ok(0));
    assert_eq!(
        resampler.process(&[0.75], &mut output),
        Err(ResampleError::StreamFinished)
    );

    resampler.reset();
    assert_eq!(resampler.process(&[0.75], &mut output), Ok(1));
    assert_eq!(output[0], 0.75);
}

#[test]
fn finish_is_idempotent_after_the_first_successful_call() {
    let mut resampler = LinearResampler::new(44_100, 48_000).unwrap();
    let input: Vec<f32> = (0..441).map(|value| value as f32).collect();
    let mut output = vec![0.0; 479];

    assert_eq!(resampler.process(&input, &mut output), Ok(479));
    let mut final_sample = [0.0; 1];
    assert_eq!(resampler.finish(&mut final_sample), Ok(1));
    assert_eq!(resampler.finish(&mut final_sample), Ok(0));
}

#[test]
fn downsampling_low_pass_reduces_tones_above_the_output_nyquist_limit() {
    let passband = downsampled_tone(1_000.0);
    let stopband = downsampled_tone(12_000.0);
    let passband_rms = rms(&passband[100..passband.len() - 100]);
    let stopband_rms = rms(&stopband[100..stopband.len() - 100]);

    assert!(
        stopband_rms < passband_rms * 0.05,
        "12 kHz aliased tone RMS {stopband_rms} should be below 5% of 1 kHz passband RMS {passband_rms}"
    );
}

#[test]
fn downsampling_filter_state_is_continuous_across_input_chunks() {
    let input: Vec<f32> = (0..4_801)
        .map(|index| {
            let time = index as f32 / 48_000.0;
            (std::f32::consts::TAU * 1_000.0 * time).sin()
                + 0.25 * (std::f32::consts::TAU * 12_000.0 * time).sin()
        })
        .collect();

    let mut whole_resampler = LinearResampler::new(48_000, 16_000).unwrap();
    let whole_count = whole_resampler
        .required_output_samples(input.len())
        .unwrap();
    let mut whole_output = vec![0.0; whole_count];
    assert_eq!(
        whole_resampler.process(&input, &mut whole_output),
        Ok(whole_count)
    );

    let mut chunked_resampler = LinearResampler::new(48_000, 16_000).unwrap();
    let mut chunked_output = vec![0.0; whole_count];
    let mut output_offset = 0;
    for chunk in input.chunks(257) {
        let required = chunked_resampler
            .required_output_samples(chunk.len())
            .unwrap();
        let end = output_offset + required;
        assert_eq!(
            chunked_resampler.process(chunk, &mut chunked_output[output_offset..end]),
            Ok(required)
        );
        output_offset = end;
    }

    assert_eq!(output_offset, whole_count);
    assert_eq!(chunked_output, whole_output);
}

#[test]
fn insufficient_downsampling_output_capacity_does_not_advance_filter_state() {
    let input = [0.0, 0.25, -0.5, 0.75, -1.0, 0.5, 0.125];
    let mut resampler = LinearResampler::new(48_000, 16_000).unwrap();
    let required = resampler.required_output_samples(input.len()).unwrap();
    let sentinel = [123.0_f32; 1];

    assert!(required > sentinel.len());
    let mut too_small = sentinel;
    assert_eq!(
        resampler.process(&input, &mut too_small),
        Err(ResampleError::OutputBufferTooSmall {
            required,
            available: sentinel.len(),
        })
    );
    assert_eq!(too_small, sentinel);

    let mut after_error = vec![0.0; required];
    assert_eq!(resampler.process(&input, &mut after_error), Ok(required));

    let mut fresh_resampler = LinearResampler::new(48_000, 16_000).unwrap();
    let mut fresh_output = vec![0.0; required];
    assert_eq!(
        fresh_resampler.process(&input, &mut fresh_output),
        Ok(required)
    );
    assert_eq!(after_error, fresh_output);
}

#[test]
fn resetting_a_downsampling_stream_clears_anti_alias_filter_history() {
    let input: Vec<f32> = (0..1_025)
        .map(|index| {
            let time = index as f32 / 48_000.0;
            (std::f32::consts::TAU * 1_000.0 * time).sin()
                + 0.25 * (std::f32::consts::TAU * 12_000.0 * time).sin()
        })
        .collect();

    let mut reused = LinearResampler::new(48_000, 16_000).unwrap();
    let first_count = reused.required_output_samples(input.len()).unwrap();
    let mut first_output = vec![0.0; first_count];
    assert_eq!(reused.process(&input, &mut first_output), Ok(first_count));

    reused.reset();
    let second_count = reused.required_output_samples(input.len()).unwrap();
    let mut second_output = vec![0.0; second_count];
    assert_eq!(reused.process(&input, &mut second_output), Ok(second_count));

    let mut fresh = LinearResampler::new(48_000, 16_000).unwrap();
    let fresh_count = fresh.required_output_samples(input.len()).unwrap();
    let mut fresh_output = vec![0.0; fresh_count];
    assert_eq!(fresh.process(&input, &mut fresh_output), Ok(fresh_count));

    assert_eq!(second_output, fresh_output);
}
