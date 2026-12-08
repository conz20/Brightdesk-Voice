use brightdesk_voice_audio::spsc::{SpscSampleBuffer, SpscWriteError};

#[test]
fn ring_preserves_fifo_order_across_wraparound() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(4).unwrap().split();

    producer.try_push(&[1.0, 2.0, 3.0]).unwrap();
    let mut first = [0.0; 2];
    assert_eq!(consumer.try_pop(&mut first), 2);
    assert_eq!(first, [1.0, 2.0]);

    producer.try_push(&[4.0, 5.0, 6.0]).unwrap();
    let mut rest = [0.0; 4];
    assert_eq!(consumer.try_pop(&mut rest), 4);
    assert_eq!(rest, [3.0, 4.0, 5.0, 6.0]);
}

#[test]
fn exact_capacity_write_is_accepted_and_overflow_is_all_or_nothing() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(3).unwrap().split();

    producer.try_push(&[0.25, 0.5, 0.75]).unwrap();
    assert_eq!(
        producer.try_push(&[0.9]),
        Err(SpscWriteError::Full {
            requested: 1,
            available: 0,
        })
    );

    let mut output = [0.0; 3];
    assert_eq!(consumer.try_pop(&mut output), 3);
    assert_eq!(output, [0.25, 0.5, 0.75]);
    assert_eq!(producer.stats().dropped_samples, 1);
}

#[test]
fn rejects_non_finite_float_input_without_publishing_partial_samples() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(4).unwrap().split();

    assert_eq!(
        producer.try_push(&[0.25, f32::NAN, 0.75]),
        Err(SpscWriteError::NonFiniteSample { index: 1 })
    );
    assert_eq!(producer.stats().queued_samples, 0);

    producer.try_push(&[0.25, 0.5]).unwrap();
    let mut output = [0.0; 2];
    assert_eq!(consumer.try_pop(&mut output), 2);
    assert_eq!(output, [0.25, 0.5]);
}

#[test]
fn converts_i16_to_normalized_f32_without_intermediate_storage() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(3).unwrap().split();

    producer.try_push_i16(&[i16::MIN, 0, i16::MAX]).unwrap();
    let mut output = [0.0; 3];
    assert_eq!(consumer.try_pop(&mut output), 3);
    assert_eq!(output[0], -1.0);
    assert_eq!(output[1], 0.0);
    assert!((output[2] - (32767.0 / 32768.0)).abs() < f32::EPSILON);
}

#[test]
fn downmixes_interleaved_audio_to_mono_in_frame_order() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(3).unwrap().split();

    producer
        .try_push_interleaved_i16_mono(&[8192, 8192, 16384, 16384, -32768, -32768], 2)
        .unwrap();

    let mut output = [0.0; 3];
    assert_eq!(consumer.try_pop(&mut output), 3);
    assert_eq!(output, [0.25, 0.5, -1.0]);
}

#[test]
fn rejects_incomplete_frames_before_publishing_any_samples() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(4).unwrap().split();

    assert_eq!(
        producer.try_push_interleaved_i16_mono(&[1, 2, 3], 2),
        Err(SpscWriteError::IncompleteFrame {
            sample_count: 3,
            channel_count: 2,
        })
    );
    assert_eq!(producer.stats().queued_samples, 0);

    assert_eq!(consumer.try_pop(&mut [0.0; 4]), 0);
}

#[test]
fn rejects_zero_channel_count() {
    let (mut producer, _) = SpscSampleBuffer::new(4).unwrap().split();

    assert_eq!(
        producer.try_push_interleaved_i16_mono(&[], 0),
        Err(SpscWriteError::InvalidChannelCount)
    );
}

#[test]
fn producer_and_consumer_preserve_fifo_order_across_threads() {
    use std::thread;

    const SAMPLE_COUNT: usize = 20_000;
    const CHUNK_SIZE: usize = 16;

    let (mut producer, mut consumer) = SpscSampleBuffer::new(64).unwrap().split();
    let producer_thread = thread::spawn(move || {
        let mut next = 0_usize;
        while next < SAMPLE_COUNT {
            let count = CHUNK_SIZE.min(SAMPLE_COUNT - next);
            let chunk: Vec<f32> = (next..next + count).map(|value| value as f32).collect();
            match producer.try_push(&chunk) {
                Ok(()) => next += count,
                Err(SpscWriteError::Full { .. }) => thread::yield_now(),
                Err(error) => panic!("unexpected producer error: {error}"),
            }
        }
        producer
    });

    let mut observed = Vec::with_capacity(SAMPLE_COUNT);
    let mut scratch = [0.0_f32; CHUNK_SIZE];
    while observed.len() < SAMPLE_COUNT {
        let count = consumer.try_pop(&mut scratch);
        if count == 0 {
            thread::yield_now();
        } else {
            observed.extend_from_slice(&scratch[..count]);
        }
    }

    let producer = producer_thread.join().unwrap();
    assert_eq!(
        observed,
        (0..SAMPLE_COUNT)
            .map(|value| value as f32)
            .collect::<Vec<_>>()
    );
    assert_eq!(producer.stats().queued_samples, 0);
}

#[test]
fn downmixes_f32_multichannel_audio_and_preserves_unused_output() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(4).unwrap().split();

    producer
        .try_push_interleaved_f32_mono(&[0.0, 0.2, 0.4, 0.6, -0.5, 0.5], 2)
        .unwrap();

    let mut output = [9.0_f32; 4];
    assert_eq!(consumer.try_pop(&mut output), 3);
    assert!((output[0] - 0.1).abs() < 0.000001);
    assert!((output[1] - 0.5).abs() < 0.000001);
    assert_eq!(output[2], 0.0);
    assert_eq!(output[3], 9.0);
}

#[test]
fn rejects_non_finite_interleaved_f32_without_publishing_frames() {
    let (mut producer, mut consumer) = SpscSampleBuffer::new(4).unwrap().split();

    assert_eq!(
        producer.try_push_interleaved_f32_mono(&[0.1, 0.2, f32::INFINITY, 0.4], 2),
        Err(SpscWriteError::NonFiniteSample { index: 2 })
    );
    assert_eq!(producer.stats().queued_samples, 0);
    assert_eq!(consumer.try_pop(&mut [0.0; 4]), 0);
}
