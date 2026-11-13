//! Bounded sample storage for a future audio processing boundary.
//!
//! The buffer allocates its storage once in BoundedSampleBuffer::new.
//! Callback-side reads and writes use Mutex::try_lock: they never wait for
//! the other side. Contention and capacity overflow are explicit drop events.

use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, TryLockError};

/// Maximum number of f32 samples held by a single buffer (4 MiB).
pub const MAX_CAPACITY_SAMPLES: usize = 1_048_576;

/// Invalid fixed buffer capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferConfigError {
    /// A zero-capacity buffer cannot accept samples.
    ZeroCapacity,
    /// The requested allocation exceeds the repository's fixed upper bound.
    CapacityTooLarge {
        /// Requested number of samples.
        requested: usize,
        /// Maximum allowed number of samples.
        maximum: usize,
    },
}

impl fmt::Display for BufferConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroCapacity => write!(f, "sample buffer capacity must be greater than zero"),
            Self::CapacityTooLarge { requested, maximum } => write!(
                f,
                "sample buffer capacity {requested} exceeds the maximum {maximum}"
            ),
        }
    }
}

impl Error for BufferConfigError {}

/// A write could not be completed without blocking or losing samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferWriteError {
    /// The entire block was rejected; no samples were written.
    Full {
        /// Number of samples in the rejected block.
        requested: usize,
        /// Free sample slots at the time of the attempt.
        available: usize,
    },
    /// The buffer was being used by its other endpoint.
    Contended,
    /// A previous panic poisoned the internal mutex.
    Poisoned,
    /// The interleaved input declared zero channels.
    InvalidChannelCount,
    /// The interleaved input ended before a complete frame was available.
    IncompleteFrame {
        /// Number of source samples supplied.
        sample_count: usize,
        /// Number of samples required for one frame.
        channel_count: usize,
    },
    /// A floating-point input contained NaN or infinity.
    NonFiniteSample {
        /// Index of the invalid sample in the supplied input slice.
        index: usize,
    },
}

impl fmt::Display for BufferWriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full { requested, available } => write!(
                f,
                "sample buffer full: requested {requested} samples, {available} available"
            ),
            Self::Contended => write!(f, "sample buffer is busy; write was dropped"),
            Self::Poisoned => write!(f, "sample buffer lock is poisoned"),
            Self::InvalidChannelCount => {\n                write!(f, "interleaved audio must contain at least one channel")\n            }
            Self::IncompleteFrame {
                sample_count,
                channel_count,
            } => write!(
                f,
                "interleaved audio has {sample_count} samples, not a complete \\u{7b}channel_count\\u{7d}-channel frame"
            ),
            Self::NonFiniteSample { index } => {
                write!(f, "audio sample at index {index} is not finite")
            }
        }
    }
}

impl Error for BufferWriteError {}

/// A read or statistics snapshot could not be completed without blocking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferAccessError {
    /// The buffer was being used by its other endpoint.
    Contended,
    /// A previous panic poisoned the internal mutex.
    Poisoned,
}

impl fmt::Display for BufferAccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Contended => write!(f, "sample buffer is busy; access was not performed"),
            Self::Poisoned => write!(f, "sample buffer lock is poisoned"),
        }
    }
}

impl Error for BufferAccessError {}

/// A non-blocking snapshot of buffer usage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferStats {
    /// Fixed number of sample slots.
    pub capacity_samples: usize,
    /// Number of samples currently queued.
    pub queued_samples: usize,
    /// Samples discarded because of contention, overflow, or a poisoned mutex.
    pub dropped_samples: u64,
}

#[derive(Debug)]
struct BufferState {
    samples: Vec<f32>,
    read_index: usize,
    len: usize,
}

/// Prototype fixed-capacity sample storage for an audio processing boundary.
///
/// Memory is allocated once during construction and is never grown. Callback
/// code must use try_push, try_push_i16, and try_pop, which return immediately
/// if the lock is busy. A contended write or a write that does not fit is
/// dropped as one complete block, and the drop count is exposed by dropped_samples.
///
/// This type stores samples only in memory. It performs no file or network I/O.
#[derive(Debug)]
pub struct BoundedSampleBuffer {
    state: Mutex<BufferState>,
    capacity: usize,
    dropped_samples: AtomicU64,
}

impl BoundedSampleBuffer {
    /// Creates a buffer with a fixed capacity measured in f32 samples.
    ///
    /// The allocation is bounded by MAX_CAPACITY_SAMPLES.
    pub fn new(capacity_samples: usize) -> Result<Self, BufferConfigError> {
        if capacity_samples == 0 {
            return Err(BufferConfigError::ZeroCapacity);
        }
        if capacity_samples > MAX_CAPACITY_SAMPLES {
            return Err(BufferConfigError::CapacityTooLarge {
                requested: capacity_samples,
                maximum: MAX_CAPACITY_SAMPLES,
            });
        }

        Ok(Self {
            state: Mutex::new(BufferState {
                samples: vec![0.0; capacity_samples],
                read_index: 0,
                len: 0,
            }),
            capacity: capacity_samples,
            dropped_samples: AtomicU64::new(0),
        })
    }

    /// Attempts to enqueue a complete block without waiting for the reader.
    ///
    /// The write is all-or-nothing. On contention, a poisoned mutex, or
    /// insufficient capacity, no part of input is written and its sample count
    /// is added to the drop counter. Empty writes are successful no-ops.
    pub fn try_push(&self, input: &[f32]) -> Result<(), BufferWriteError> {
        if let Some(index) = input.iter().position(|sample| !sample.is_finite()) {
            return Err(BufferWriteError::NonFiniteSample { index });
        }

        self.try_push_with(input.len(), |first, second| {
            let first_len = first.len();
            first.copy_from_slice(&input[..first_len]);
            second.copy_from_slice(&input[first_len..]);
        })
    }

    /// Converts signed 16-bit PCM samples to normalized f32 and enqueues them.
    ///
    /// The conversion maps -32768 to -1.0 and 32767 to 32767/32768. It uses
    /// the same fixed storage and non-blocking write path as try_push; no
    /// temporary sample vector or other allocation is created.
    ///
    /// The write is all-or-nothing. Empty writes are successful no-ops.
    pub fn try_push_i16(&self, input: &[i16]) -> Result<(), BufferWriteError> {
        self.try_push_with(input.len(), |first, second| {
            let first_len = first.len();

            for (destination, source) in first.iter_mut().zip(&input[..first_len]) {
                *destination = f32::from(*source) / 32_768.0;
            }

            for (destination, source) in second.iter_mut().zip(&input[first_len..]) {
                *destination = f32::from(*source) / 32_768.0;
            }
        })
    }

    /// Downmixes interleaved signed 16-bit PCM frames to mono and enqueues them.
    ///
    /// Each output frame is the arithmetic mean of its channels. The result is
    /// normalized to the f32 range using 32768 as the divisor. The conversion
    /// writes directly into preallocated ring-buffer storage; it creates no
    /// temporary sample vector. The complete input must contain whole frames.
    ///
    /// Capacity and contention are measured in output (mono) samples.
    pub fn try_push_interleaved_i16_mono(
        &self,
        input: &[i16],
        channel_count: usize,
    ) -> Result<(), BufferWriteError> {
        if channel_count == 0 {
            return Err(BufferWriteError::InvalidChannelCount);
        }
        if input.len() % channel_count != 0 {
            return Err(BufferWriteError::IncompleteFrame {
                sample_count: input.len(),
                channel_count,
            });
        }

        let frame_count = input.len() / channel_count;
        self.try_push_with(frame_count, |first, second| {
            let first_frames = first.len();
            for (frame_index, destination) in first.iter_mut().enumerate() {
                let source_start = frame_index * channel_count;
                let sum: f64 = input[source_start..source_start + channel_count]
                    .iter()
                    .map(|sample| f64::from(*sample) / 32_768.0)
                    .sum();
                *destination = (sum / channel_count as f64) as f32;
            }

            for (frame_index, destination) in second.iter_mut().enumerate() {
                let source_frame = first_frames + frame_index;
                let source_start = source_frame * channel_count;
                let sum: f64 = input[source_start..source_start + channel_count]
                    .iter()
                    .map(|sample| f64::from(*sample) / 32_768.0)
                    .sum();
                *destination = (sum / channel_count as f64) as f32;
            }
        })
    }

    /// Downmixes interleaved f32 PCM frames to mono and enqueues them.
    ///
    /// Each output frame is the arithmetic mean of its channels. Non-finite
    /// source samples and incomplete frames are rejected before the buffer is
    /// modified. Conversion writes directly into preallocated ring-buffer
    /// storage and creates no temporary sample vector.
    ///
    /// Capacity and contention are measured in output (mono) samples.
    pub fn try_push_interleaved_f32_mono(
        &self,
        input: &[f32],
        channel_count: usize,
    ) -> Result<(), BufferWriteError> {
        if channel_count == 0 {
            return Err(BufferWriteError::InvalidChannelCount);
        }
        if input.len() % channel_count != 0 {
            return Err(BufferWriteError::IncompleteFrame {
                sample_count: input.len(),
                channel_count,
            });
        }
        if let Some(index) = input.iter().position(|sample| !sample.is_finite()) {
            return Err(BufferWriteError::NonFiniteSample { index });
        }

        let frame_count = input.len() / channel_count;
        self.try_push_with(frame_count, |first, second| {
            let first_frames = first.len();
            for (frame_index, destination) in first.iter_mut().enumerate() {
                let source_start = frame_index * channel_count;
                let sum: f64 = input[source_start..source_start + channel_count]
                    .iter()
                    .map(|sample| f64::from(*sample))
                    .sum();
                *destination = (sum / channel_count as f64) as f32;
            }

            for (frame_index, destination) in second.iter_mut().enumerate() {
                let source_frame = first_frames + frame_index;
                let source_start = source_frame * channel_count;
                let sum: f64 = input[source_start..source_start + channel_count]
                    .iter()
                    .map(|sample| f64::from(*sample))
                    .sum();
                *destination = (sum / channel_count as f64) as f32;
            }
        })
    }

    /// Copies up to output.len() queued samples into output without waiting.
    ///
    /// Returns the number of samples copied. If the buffer is empty, returns
    /// zero and leaves output unchanged. Any unused tail of output is also
    /// left unchanged.
    pub fn try_pop(&self, output: &mut [f32]) -> Result<usize, BufferAccessError> {
        if output.is_empty() {
            return Ok(0);
        }

        let mut state = match self.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) => return Err(BufferAccessError::Contended),
            Err(TryLockError::Poisoned(_)) => return Err(BufferAccessError::Poisoned),
        };

        let count = output.len().min(state.len);
        let read_index = state.read_index;
        let first_segment_len = count.min(self.capacity - read_index);

        output[..first_segment_len]
            .copy_from_slice(&state.samples[read_index..read_index + first_segment_len]);

        let second_segment_len = count - first_segment_len;
        if second_segment_len > 0 {
            output[first_segment_len..count]
                .copy_from_slice(&state.samples[..second_segment_len]);
        }

        state.read_index = (read_index + count) % self.capacity;
        state.len -= count;

        Ok(count)
    }

    /// Returns the total samples discarded by full, contended, or poisoned writes.
    #[must_use]
    pub fn dropped_samples(&self) -> u64 {
        self.dropped_samples.load(Ordering::Relaxed)
    }

    /// Tries to return a snapshot without waiting for the current user.
    pub fn try_stats(&self) -> Result<BufferStats, BufferAccessError> {
        let state = match self.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) => return Err(BufferAccessError::Contended),
            Err(TryLockError::Poisoned(_)) => return Err(BufferAccessError::Poisoned),
        };

        Ok(BufferStats {
            capacity_samples: self.capacity,
            queued_samples: state.len,
            dropped_samples: self.dropped_samples(),
        })
    }

    fn try_push_with<F>(
        &self,
        input_len: usize,
        write_samples: F,
    ) -> Result<(), BufferWriteError>
    where
        F: FnOnce(&mut [f32], &mut [f32]),
    {
        if input_len == 0 {
            return Ok(());
        }

        let mut state = match self.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) => {
                self.record_dropped(input_len);
                return Err(BufferWriteError::Contended);
            }
            Err(TryLockError::Poisoned(_)) => {
                self.record_dropped(input_len);
                return Err(BufferWriteError::Poisoned);
            }
        };

        let available = self.capacity - state.len;
        if input_len > available {
            self.record_dropped(input_len);
            return Err(BufferWriteError::Full {
                requested: input_len,
                available,
            });
        }

        let write_index = (state.read_index + state.len) % self.capacity;
        let first_segment_len = input_len.min(self.capacity - write_index);
        let second_segment_len = input_len - first_segment_len;
        let (before_write, from_write) = state.samples.split_at_mut(write_index);

        write_samples(
            &mut from_write[..first_segment_len],
            &mut before_write[..second_segment_len],
        );
        state.len += input_len;

        Ok(())
    }

    fn record_dropped(&self, samples: usize) {
        self.dropped_samples
            .fetch_add(samples as u64, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc};
    use std::thread;
    use std::time::Duration;

    fn run_while_another_thread_holds_lock<T, F>(
        buffer: Arc<BoundedSampleBuffer>,
        operation: F,
    ) -> (T, bool)
    where
        T: Send + 'static,
        F: FnOnce(Arc<BoundedSampleBuffer>) -> T + Send + 'static,
    {
        let (lock_ready_tx, lock_ready_rx) = mpsc::sync_channel(0);
        let (release_tx, release_rx) = mpsc::sync_channel(0);

        let lock_buffer = Arc::clone(&buffer);
        let lock_thread = thread::spawn(move || {
            let guard = lock_buffer
                .state
                .try_lock()
                .expect("test lock should start unlocked");
            lock_ready_tx
                .send(())
                .expect("test should be waiting for the lock");
            release_rx
                .recv()
                .expect("test should release the held lock");
            drop(guard);
        });

        lock_ready_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("worker should acquire the test lock");

        let (result_tx, result_rx) = mpsc::channel();
        let operation_thread = thread::spawn(move || {
            result_tx
                .send(operation(buffer))
                .expect("test should receive the operation result");
        });

        let result_while_locked = result_rx.recv_timeout(Duration::from_secs(5));
        let returned_without_waiting = result_while_locked.is_ok();

        release_tx
            .send(())
            .expect("lock holder should receive the release signal");
        lock_thread.join().expect("lock holder should complete");

        let result = match result_while_locked {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => result_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("operation should finish after the lock is released"),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                panic!("operation thread ended without sending a result")
            }
        };
        operation_thread
            .join()
            .expect("operation thread should complete");

        (result, returned_without_waiting)
    }

    #[test]
    fn matches_reference_queue_across_deterministic_operation_sequences() {
        use std::collections::VecDeque;

        for capacity in 1..=5 {
            let buffer = BoundedSampleBuffer::new(capacity).unwrap();
            let mut expected = VecDeque::new();
            let mut expected_dropped = 0_u64;

            for step in 0..64 {
                let input_len = step % (capacity + 2);
                let input: Vec<f32> = (0..input_len)
                    .map(|sample| (step * 10 + sample) as f32)
                    .collect();
                let available = capacity - expected.len();

                if input_len == 0 || input_len <= available {
                    assert_eq!(buffer.try_push(&input), Ok(()));
                    expected.extend(input.iter().copied());
                } else {
                    assert_eq!(
                        buffer.try_push(&input),
                        Err(BufferWriteError::Full {
                            requested: input_len,
                            available,
                        })
                    );
                    expected_dropped += input_len as u64;
                }

                let output_len = (step + capacity) % (capacity + 2);
                let expected_count = output_len.min(expected.len());
                let mut output = vec![-1.0; output_len];

                assert_eq!(buffer.try_pop(&mut output), Ok(expected_count));

                for actual in output.iter().take(expected_count) {
                    assert_eq!(*actual, expected.pop_front().unwrap());
                }
                assert!(output[expected_count..].iter().all(|sample| *sample == -1.0));

                assert_eq!(
                    buffer.try_stats().unwrap(),
                    BufferStats {
                        capacity_samples: capacity,
                        queued_samples: expected.len(),
                        dropped_samples: expected_dropped,
                    }
                );
            }
        }
    }

    #[test]
    fn rejects_zero_capacity() {
        assert_eq!(
            BoundedSampleBuffer::new(0).unwrap_err(),
            BufferConfigError::ZeroCapacity
        );
    }

    #[test]
    fn accepts_capacity_at_the_configured_maximum() {
        let buffer = BoundedSampleBuffer::new(MAX_CAPACITY_SAMPLES).unwrap();

        assert_eq!(
            buffer.try_stats().unwrap(),
            BufferStats {
                capacity_samples: MAX_CAPACITY_SAMPLES,
                queued_samples: 0,
                dropped_samples: 0,
            }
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
    fn rejects_a_block_larger_than_an_empty_buffer_without_partial_write() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();

        assert_eq!(
            buffer.try_push(&[1.0, 2.0, 3.0]),
            Err(BufferWriteError::Full {
                requested: 3,
                available: 2,
            })
        );
        assert_eq!(buffer.try_stats().unwrap().queued_samples, 0);
        assert_eq!(buffer.dropped_samples(), 3);
    }

    #[test]
    fn accepts_a_write_that_exactly_fills_the_buffer() {
        let buffer = BoundedSampleBuffer::new(3).unwrap();

        assert_eq!(buffer.try_push(&[1.0, 2.0, 3.0]), Ok(()));
        assert_eq!(buffer.try_stats().unwrap().queued_samples, 3);

        let mut output = [0.0; 3];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 3);
        assert_eq!(output, [1.0, 2.0, 3.0]);
        assert_eq!(buffer.dropped_samples(), 0);
    }

    #[test]
    fn wrapped_overflow_rejects_the_entire_block_without_corrupting_queued_samples() {
        let buffer = BoundedSampleBuffer::new(4).unwrap();
        buffer.try_push(&[1.0, 2.0, 3.0]).unwrap();

        let mut first = [0.0; 2];
        assert_eq!(buffer.try_pop(&mut first).unwrap(), 2);
        assert_eq!(first, [1.0, 2.0]);

        buffer.try_push(&[4.0, 5.0]).unwrap();
        assert_eq!(
            buffer.try_push(&[6.0, 7.0]),
            Err(BufferWriteError::Full {
                requested: 2,
                available: 1,
            })
        );

        let mut remaining = [0.0; 3];
        assert_eq!(buffer.try_pop(&mut remaining).unwrap(), 3);
        assert_eq!(remaining, [3.0, 4.0, 5.0]);
        assert_eq!(buffer.dropped_samples(), 2);
    }

    #[test]
    fn empty_push_is_a_successful_no_op() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();

        assert_eq!(buffer.try_push(&[]), Ok(()));
        assert_eq!(
            buffer.try_stats().unwrap(),
            BufferStats {
                capacity_samples: 2,
                queued_samples: 0,
                dropped_samples: 0,
            }
        );
    }

    #[test]
    fn empty_pop_returns_zero() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();
        let mut output = [7.0; 2];

        assert_eq!(buffer.try_pop(&mut output).unwrap(), 0);
        assert_eq!(output, [7.0, 7.0]);
    }

    #[test]
    fn partial_pop_preserves_the_unused_output_tail() {
        let buffer = BoundedSampleBuffer::new(4).unwrap();
        buffer.try_push(&[1.0, 2.0]).unwrap();

        let mut output = [9.0; 4];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 2);
        assert_eq!(output, [1.0, 2.0, 9.0, 9.0]);
        assert_eq!(buffer.try_stats().unwrap().queued_samples, 0);
    }

    #[test]
    fn callback_push_returns_contended_without_waiting_for_another_thread() {
        let buffer = Arc::new(BoundedSampleBuffer::new(4).unwrap());
        let (result, returned_without_waiting) =
            run_while_another_thread_holds_lock(Arc::clone(&buffer), |buffer| {
                buffer.try_push(&[1.0, 2.0])
            });

        assert!(
            returned_without_waiting,
            "buffer operation waited for the other endpoint"
        );
        assert_eq!(result, Err(BufferWriteError::Contended));
        assert_eq!(buffer.dropped_samples(), 2);
    }

    #[test]
    fn callback_pop_returns_contended_without_waiting_for_another_thread() {
        let buffer = Arc::new(BoundedSampleBuffer::new(4).unwrap());
        let (result, returned_without_waiting) =
            run_while_another_thread_holds_lock(buffer, |buffer| {
                let mut output = [0.0; 2];
                buffer.try_pop(&mut output)
            });

        assert!(
            returned_without_waiting,
            "buffer operation waited for the other endpoint"
        );
        assert_eq!(result, Err(BufferAccessError::Contended));
    }

    #[test]
    fn stats_returns_contended_without_waiting_for_another_thread() {
        let buffer = Arc::new(BoundedSampleBuffer::new(4).unwrap());
        let (result, returned_without_waiting) =
            run_while_another_thread_holds_lock(buffer, |buffer| buffer.try_stats());

        assert!(
            returned_without_waiting,
            "statistics waited for the buffer lock"
        );
        assert_eq!(result, Err(BufferAccessError::Contended));
    }

    #[test]
    fn poisoned_lock_rejects_access_and_counts_dropped_writes() {
        let buffer = BoundedSampleBuffer::new(3).unwrap();

        let panic_result = std::panic::catch_unwind(|| {
            let _guard = buffer.state.lock().unwrap();
            panic!("poison the buffer mutex for this test");
        });
        assert!(panic_result.is_err());

        assert_eq!(
            buffer.try_push(&[1.0, 2.0]),
            Err(BufferWriteError::Poisoned)
        );
        assert_eq!(buffer.dropped_samples(), 2);

        let mut output = [0.0; 2];
        assert_eq!(buffer.try_pop(&mut output), Err(BufferAccessError::Poisoned));
        assert_eq!(buffer.try_stats(), Err(BufferAccessError::Poisoned));
    }

    #[test]
    fn stats_report_capacity_queued_and_dropped_samples() {
        let buffer = BoundedSampleBuffer::new(3).unwrap();
        buffer.try_push(&[1.0, 2.0]).unwrap();

        assert_eq!(
            buffer.try_stats().unwrap(),
            BufferStats {
                capacity_samples: 3,
                queued_samples: 2,
                dropped_samples: 0,
            }
        );
    }

    #[test]
    fn i16_input_is_normalized_to_the_f32_sample_range() {
        let buffer = BoundedSampleBuffer::new(3).unwrap();

        assert_eq!(buffer.try_push_i16(&[i16::MIN, 0, i16::MAX]), Ok(()));

        let mut output = [0.0; 3];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 3);
        assert_eq!(
            output,
            [-1.0, 0.0, f32::from(i16::MAX) / 32_768.0]
        );
    }

    #[test]
    fn i16_conversion_preserves_fifo_order_across_ring_wraparound() {
        let buffer = BoundedSampleBuffer::new(5).unwrap();
        buffer.try_push_i16(&[8_192, 16_384, 24_576]).unwrap();

        let mut first = [0.0; 2];
        assert_eq!(buffer.try_pop(&mut first).unwrap(), 2);
        assert_eq!(first, [0.25, 0.5]);

        buffer.try_push_i16(&[i16::MIN, 0, i16::MAX]).unwrap();

        let mut remaining = [0.0; 4];
        assert_eq!(buffer.try_pop(&mut remaining).unwrap(), 4);
        assert_eq!(
            remaining,
            [
                0.75,
                -1.0,
                0.0,
                f32::from(i16::MAX) / 32_768.0
            ]
        );
    }

    #[test]
    fn oversized_i16_write_is_atomic_and_counts_rejected_samples() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();

        assert_eq!(
            buffer.try_push_i16(&[1, 2, 3]),
            Err(BufferWriteError::Full {
                requested: 3,
                available: 2,
            })
        );
        assert_eq!(buffer.try_stats().unwrap().queued_samples, 0);
        assert_eq!(buffer.dropped_samples(), 3);
    }

    #[test]
    fn i16_callback_push_returns_contended_without_waiting() {
        let buffer = Arc::new(BoundedSampleBuffer::new(4).unwrap());
        let (result, returned_without_waiting) =
            run_while_another_thread_holds_lock(Arc::clone(&buffer), |buffer| {
                buffer.try_push_i16(&[i16::MAX, i16::MIN])
            });

        assert!(
            returned_without_waiting,
            "i16 conversion waited for the other endpoint"
        );
        assert_eq!(result, Err(BufferWriteError::Contended));
        assert_eq!(buffer.dropped_samples(), 2);
    }


    #[test]
    fn interleaved_i16_stereo_is_downmixed_to_mono_in_frame_order() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();

        assert_eq!(
            buffer.try_push_interleaved_i16_mono(&[i16::MAX, i16::MIN, 16_384, 8_192], 2),
            Ok(())
        );

        let mut output = [0.0; 2];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 2);
        assert!((output[0] + (1.0 / 65_536.0)).abs() < 0.000001);
        assert_eq!(output[1], 0.375);
    }

    #[test]
    fn interleaved_f32_stereo_is_averaged_per_frame() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();

        assert_eq!(
            buffer.try_push_interleaved_f32_mono(&[0.25, 0.75, -0.5, 0.5], 2),
            Ok(())
        );

        let mut output = [0.0; 2];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 2);
        assert_eq!(output, [0.5, 0.0]);
    }

    #[test]
    fn interleaved_downmix_supports_more_than_two_channels() {
        let buffer = BoundedSampleBuffer::new(1).unwrap();

        assert_eq!(
            buffer.try_push_interleaved_f32_mono(&[0.0, 0.3, 0.6, 0.9], 4),
            Ok(())
        );

        let mut output = [0.0; 1];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 1);
        assert!((output[0] - 0.45).abs() < 0.000001);
    }

    #[test]
    fn interleaved_input_rejects_zero_channels() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();

        assert_eq!(
            buffer.try_push_interleaved_i16_mono(&[], 0),
            Err(BufferWriteError::InvalidChannelCount)
        );
    }

    #[test]
    fn interleaved_input_rejects_incomplete_frames_without_partial_write() {
        let buffer = BoundedSampleBuffer::new(3).unwrap();
        buffer.try_push(&[0.25]).unwrap();

        assert_eq!(
            buffer.try_push_interleaved_i16_mono(&[1, 2, 3], 2),
            Err(BufferWriteError::IncompleteFrame {
                sample_count: 3,
                channel_count: 2,
            })
        );

        let mut output = [0.0; 3];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 1);
        assert_eq!(output[0], 0.25);
        assert_eq!(buffer.try_stats().unwrap().queued_samples, 0);
    }

    #[test]
    fn interleaved_overflow_rejects_whole_frames_and_counts_mono_samples() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();
        buffer.try_push(&[0.1, 0.2]).unwrap();

        assert_eq!(
            buffer.try_push_interleaved_i16_mono(&[1, 2, 3, 4], 2),
            Err(BufferWriteError::Full {
                requested: 2,
                available: 0,
            })
        );

        let mut output = [0.0; 2];
        assert_eq!(buffer.try_pop(&mut output).unwrap(), 2);
        assert_eq!(output, [0.1, 0.2]);
        assert_eq!(buffer.dropped_samples(), 2);
    }

    #[test]
    fn interleaved_downmix_preserves_frame_order_across_ring_wraparound() {
        let buffer = BoundedSampleBuffer::new(3).unwrap();
        buffer
            .try_push_interleaved_i16_mono(&[8_192, 8_192, 16_384, 16_384], 2)
            .unwrap();

        let mut first = [0.0; 1];
        assert_eq!(buffer.try_pop(&mut first).unwrap(), 1);
        assert_eq!(first, [0.25]);

        buffer
            .try_push_interleaved_i16_mono(&[24_576, 24_576, i16::MIN, i16::MIN], 2)
            .unwrap();

        let mut rest = [0.0; 3];
        assert_eq!(buffer.try_pop(&mut rest).unwrap(), 3);
        assert_eq!(rest, [0.5, 0.75, -1.0]);
    }

    #[test]
    fn interleaved_f32_rejects_non_finite_samples_before_writing() {
        let buffer = BoundedSampleBuffer::new(2).unwrap();

        assert_eq!(
            buffer.try_push_interleaved_f32_mono(&[0.25, f32::NAN], 2),
            Err(BufferWriteError::NonFiniteSample { index: 1 })
        );
        assert_eq!(buffer.try_stats().unwrap().queued_samples, 0);
    }

    #[test]
    fn interleaved_conversion_returns_contended_without_waiting() {
        let buffer = Arc::new(BoundedSampleBuffer::new(4).unwrap());
        let (result, returned_without_waiting) =
            run_while_another_thread_holds_lock(Arc::clone(&buffer), |buffer| {
                buffer.try_push_interleaved_i16_mono(&[i16::MAX, i16::MIN, 0, 0], 2)
            });

        assert!(
            returned_without_waiting,
            "interleaved conversion waited for the other endpoint"
        );
        assert_eq!(result, Err(BufferWriteError::Contended));
        assert_eq!(buffer.dropped_samples(), 2);
    }

}
