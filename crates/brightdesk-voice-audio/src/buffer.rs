//! Bounded, non-blocking sample storage for real-time audio callbacks.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_capacity() {
        assert_eq!(
            BoundedSampleBuffer::new(0).unwrap_err(),
            BufferConfigError::ZeroCapacity
        );
    }

    #[test]
    fn rejects_capacity_above_limit() {
        assert_eq!(
            BoundedSampleBuffer::new(MAX_CAPACITY_SAMPLES + 1).unwrap_err(),
            BufferConfigError::CapacityTooLarge {
                requested: MAX_CAPACITY_SAMPLES + 1,
                maximum: MAX_CAPACITY_SAMPLES,
            }
        );
    }

    #[test]
    fn push_and_pop_preserve_sample_order() {
        let buffer = BoundedSampleBuffer::new(4).unwrap();
        buffer.try_push(&[0.1, 0.2, 0.3]).unwrap();

        let mut output = [0.0; 3];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 3);
        assert_eq!(output, [0.1, 0.2, 0.3]);
    }

    #[test]
    fn wraps_around_without_reordering() {
        let buffer = BoundedSampleBuffer::new(4).unwrap();
        buffer.try_push(&[1.0, 2.0, 3.0]).unwrap();

        let mut first = [0.0; 2];
        assert_eq!(buffer.try_pop(&mut first).unwrap(), 2);
        assert_eq!(first, [1.0, 2.0]);

        buffer.try_push(&[4.0, 5.0, 6.0]).unwrap();

        let mut rest = [0.0; 4];
        assert_eq!(buffer.try_pop(&mut rest).unwrap(), 4);
        assert_eq!(rest, [3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn full_push_is_atomic_and_counts_dropped_samples() {
        let buffer = BoundedSampleBuffer::new(3).unwrap();
        buffer.try_push(&[1.0, 2.0]).unwrap();

        assert_eq!(
            buffer.try_push(&[3.0, 4.0]),
            Err(BufferWriteError::Full {
                requested: 2,
                available: 1,
            })
        );

        let mut output = [0.0; 3];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 2);
        assert_eq!(&output[..2], &[1.0, 2.0]);
        assert_eq!(buffer.dropped_samples(), 2);
    }

    #[test]
    fn empty_pop_returns_zero() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();
        let mut output = [7.0; 2];

        assert_eq!(buffer.try_pop(&mut output).unwrap(), 0);
        assert_eq!(output, [7.0, 7.0]);
    }

    #[test]
    fn callback_push_never_waits_for_a_contended_lock() {
        let buffer = BoundedSampleBuffer::new(4).unwrap();
        let guard = buffer.state.try_lock().unwrap();

        assert_eq!(
            buffer.try_push(&[1.0, 2.0]),
            Err(BufferWriteError::Contended)
        );
        assert_eq!(buffer.dropped_samples(), 2);

        drop(guard);
    }

    #[test]
    fn callback_pop_never_waits_for_a_contended_lock() {
        let buffer = BoundedSampleBuffer::new(4).unwrap();
        let guard = buffer.state.try_lock().unwrap();
        let mut output = [0.0; 2];

        assert_eq!(buffer.try_pop(&mut output), Err(BufferReadError::Contended));

        drop(guard);
    }
}
