//! Single-producer/single-consumer audio ring buffer.
//!
//! The callback owns the producer endpoint and one worker owns the consumer
//! endpoint. Endpoints are not Clone and methods require mutable access, so
//! safe Rust prevents concurrent use of either side by multiple callers.
//!
//! Sample slots are atomic bit patterns. The producer publishes a complete
//! write with a Release store; the consumer observes it with Acquire. The
//! consumer publishes released capacity in the same way. No mutex or
//! per-operation allocation is used.

use crate::buffer::{BufferConfigError, MAX_CAPACITY_SAMPLES};
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug)]
struct SpscInner {
    samples: Vec<AtomicU32>,
    capacity: usize,
    read_index: AtomicUsize,
    write_index: AtomicUsize,
    dropped_samples: AtomicU64,
}

/// Constructor for one bounded single-producer/single-consumer sample ring.
///
/// Call `split` exactly once to obtain its unique producer and consumer
/// endpoints. The ring owns its fixed sample storage until both endpoints drop.
#[derive(Debug)]
pub struct SpscSampleBuffer {
    inner: Arc<SpscInner>,
}

/// The only write endpoint for an SPSC audio ring.
///
/// Move this endpoint into the microphone callback or capture thread. It is
/// intentionally not Clone, and every write requires exclusive access.
#[derive(Debug)]
pub struct SpscProducer {
    inner: Arc<SpscInner>,
    // Physical position wraps at capacity, independently of occupancy counters.
    write_slot: usize,
}

/// The only read endpoint for an SPSC audio ring.
///
/// Move this endpoint into the recognition worker. It is intentionally not
/// Clone, and every read requires exclusive access.
#[derive(Debug)]
pub struct SpscConsumer {
    inner: Arc<SpscInner>,
    // Physical position wraps at capacity, independently of occupancy counters.
    read_slot: usize,
}

/// A write rejected before any part of its samples was published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpscWriteError {
    /// The complete block did not fit in the available ring capacity.
    Full {
        /// Number of mono samples requested.
        requested: usize,
        /// Number of free sample slots at the time of the attempt.
        available: usize,
    },
    /// The interleaved input declared zero channels.
    InvalidChannelCount,
    /// The interleaved input did not contain a complete final frame.
    IncompleteFrame {
        /// Number of interleaved source samples supplied.
        sample_count: usize,
        /// Number of channels in one interleaved frame.
        channel_count: usize,
    },
    /// A floating-point input contained NaN or infinity.
    NonFiniteSample {
        /// Index of the invalid source sample.
        index: usize,
    },
}

impl fmt::Display for SpscWriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full { requested, available } => write!(
                f,
                "audio ring full: requested {requested} samples, {available} available"
            ),
            Self::InvalidChannelCount => {
                f.write_str("interleaved audio must contain at least one channel")
            }
            Self::IncompleteFrame {
                sample_count,
                channel_count,
            } => write!(
                f,
                "interleaved audio has {sample_count} samples, not a complete {channel_count}-channel frame"
            ),
            Self::NonFiniteSample { index } => {
                write!(f, "audio sample at index {index} is not finite")
            }
        }
    }
}

impl Error for SpscWriteError {}

/// A best-effort, content-free snapshot of SPSC ring usage.
///
/// The queued count is clamped to capacity because producer and consumer
/// indices may advance while a concurrent snapshot is being read. Audio
/// transfer correctness does not depend on this diagnostic snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpscBufferStats {
    /// Fixed number of mono sample slots.
    pub capacity_samples: usize,
    /// Best-effort number of currently queued samples.
    pub queued_samples: usize,
    /// Samples in write attempts rejected because the ring was full.
    pub dropped_samples: u64,
}

impl SpscSampleBuffer {
    /// Allocates a fixed-capacity ring and returns a handle that can be split.
    ///
    /// Capacity is measured in mono f32 samples and is limited to 4 MiB of
    /// sample payload, matching the existing Brightdesk audio-buffer limit.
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

        let samples: Vec<AtomicU32> = std::iter::repeat_with(|| AtomicU32::new(0))
            .take(capacity_samples)
            .collect();

        Ok(Self {
            inner: Arc::new(SpscInner {
                samples,
                capacity: capacity_samples,
                read_index: AtomicUsize::new(0),
                write_index: AtomicUsize::new(0),
                dropped_samples: AtomicU64::new(0),
            }),
        })
    }

    /// Splits the ring into its unique producer and consumer endpoints.
    ///
    /// The constructor handle is consumed. Do not create additional endpoints
    /// for the same ring; the SPSC ownership contract requires exactly one
    /// producer and one consumer.
    pub fn split(self) -> (SpscProducer, SpscConsumer) {
        let producer_inner = Arc::clone(&self.inner);
        let consumer_inner = self.inner;
        (
            SpscProducer {
                inner: producer_inner,
                write_slot: 0,
            },
            SpscConsumer {
                inner: consumer_inner,
                read_slot: 0,
            },
        )
    }
}

impl SpscProducer {
    /// Enqueues a complete block of finite mono f32 samples without locking.
    ///
    /// The full block is published atomically with respect to the consumer:
    /// the consumer cannot observe a partially written block. A full ring
    /// rejects the complete block and increments the rejected-sample counter.
    pub fn try_push(&mut self, input: &[f32]) -> Result<(), SpscWriteError> {
        if let Some(index) = input.iter().position(|sample| !sample.is_finite()) {
            return Err(SpscWriteError::NonFiniteSample { index });
        }

        self.try_push_with(input.len(), |index| input[index])
    }

    /// Converts signed 16-bit PCM to normalized f32 in the ring without
    /// allocating an intermediate sample vector.
    ///
    /// -32768 maps to -1.0 and 32767 maps to 32767/32768.
    pub fn try_push_i16(&mut self, input: &[i16]) -> Result<(), SpscWriteError> {
        self.try_push_with(input.len(), |index| f32::from(input[index]) / 32_768.0)
    }

    /// Downmixes interleaved signed 16-bit PCM to mono and publishes complete
    /// frames directly into the ring without an intermediate allocation.
    pub fn try_push_interleaved_i16_mono(
        &mut self,
        input: &[i16],
        channel_count: usize,
    ) -> Result<(), SpscWriteError> {
        if channel_count == 0 {
            return Err(SpscWriteError::InvalidChannelCount);
        }
        if !input.len().is_multiple_of(channel_count) {
            return Err(SpscWriteError::IncompleteFrame {
                sample_count: input.len(),
                channel_count,
            });
        }

        let frame_count = input.len() / channel_count;
        self.try_push_with(frame_count, |frame_index| {
            let start = frame_index * channel_count;
            let sum: f64 = input[start..start + channel_count]
                .iter()
                .map(|sample| f64::from(*sample) / 32_768.0)
                .sum();
            (sum / channel_count as f64) as f32
        })
    }

    /// Downmixes interleaved finite f32 PCM to mono and publishes complete
    /// frames directly into the ring without an intermediate allocation.
    pub fn try_push_interleaved_f32_mono(
        &mut self,
        input: &[f32],
        channel_count: usize,
    ) -> Result<(), SpscWriteError> {
        if channel_count == 0 {
            return Err(SpscWriteError::InvalidChannelCount);
        }
        if !input.len().is_multiple_of(channel_count) {
            return Err(SpscWriteError::IncompleteFrame {
                sample_count: input.len(),
                channel_count,
            });
        }
        if let Some(index) = input.iter().position(|sample| !sample.is_finite()) {
            return Err(SpscWriteError::NonFiniteSample { index });
        }

        let frame_count = input.len() / channel_count;
        self.try_push_with(frame_count, |frame_index| {
            let start = frame_index * channel_count;
            let sum: f64 = input[start..start + channel_count]
                .iter()
                .map(|sample| f64::from(*sample))
                .sum();
            (sum / channel_count as f64) as f32
        })
    }

    /// Returns a best-effort content-free buffer statistics snapshot.
    pub fn stats(&self) -> SpscBufferStats {
        self.inner.stats()
    }

    fn try_push_with<F>(&mut self, input_len: usize, mut sample_at: F) -> Result<(), SpscWriteError>
    where
        F: FnMut(usize) -> f32,
    {
        if input_len == 0 {
            return Ok(());
        }

        let write = self.inner.write_index.load(Ordering::Relaxed);
        let read = self.inner.read_index.load(Ordering::Acquire);
        let queued = write.wrapping_sub(read);
        let available = self.inner.capacity.saturating_sub(queued);

        if input_len > available {
            self.inner.record_dropped_samples(input_len);
            return Err(SpscWriteError::Full {
                requested: input_len,
                available,
            });
        }

        let mut slot = self.write_slot;
        for offset in 0..input_len {
            self.inner.samples[slot].store(sample_at(offset).to_bits(), Ordering::Relaxed);
            slot = advance_slot(slot, 1, self.inner.capacity);
        }

        // Advance the producer-owned slot cursor only after the full block is written.
        self.write_slot = slot;

        // Publish only after every slot in the complete write is ready.
        self.inner
            .write_index
            .store(write.wrapping_add(input_len), Ordering::Release);
        Ok(())
    }
}

impl SpscConsumer {
    /// Copies up to output.len() queued mono samples without locking.
    ///
    /// The returned count may be smaller than the requested output length. If
    /// the ring is empty, zero is returned and the output slice is unchanged.
    pub fn try_pop(&mut self, output: &mut [f32]) -> usize {
        if output.is_empty() {
            return 0;
        }

        let read = self.inner.read_index.load(Ordering::Relaxed);
        let write = self.inner.write_index.load(Ordering::Acquire);
        let available = write.wrapping_sub(read).min(self.inner.capacity);
        let count = output.len().min(available);

        let mut slot = self.read_slot;
        for destination in output[..count].iter_mut() {
            let sample = self.inner.samples[slot].load(Ordering::Relaxed);
            *destination = f32::from_bits(sample);

            // Clear the consumed PCM before publishing this slot as reusable.
            // The producer observes the following Release/Acquire hand-off
            // before it can write to this physical slot again.
            self.inner.samples[slot].store(0, Ordering::Relaxed);
            slot = advance_slot(slot, 1, self.inner.capacity);
        }

        // Advance the consumer-owned slot cursor only after copying and clearing.
        self.read_slot = slot;

        // Release slots only after their samples have been copied and cleared.
        self.inner
            .read_index
            .store(read.wrapping_add(count), Ordering::Release);
        count
    }

    /// Returns a best-effort content-free buffer statistics snapshot.
    pub fn stats(&self) -> SpscBufferStats {
        self.inner.stats()
    }
}

/// Advance a physical ring slot without deriving it from a wrapping
/// monotonic sequence counter. Callers keep slot below non-zero capacity
/// and advance by one sample per iteration, avoiding usize overflow.
#[inline]
fn advance_slot(slot: usize, count: usize, capacity: usize) -> usize {
    let remaining = capacity - slot;
    if count >= remaining {
        count - remaining
    } else {
        slot + count
    }
}

impl SpscInner {
    fn record_dropped_samples(&self, count: usize) {
        let count = u64::try_from(count).unwrap_or(u64::MAX);
        let mut current = self.dropped_samples.load(Ordering::Relaxed);
        loop {
            let next = current.saturating_add(count);
            match self.dropped_samples.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(observed) => current = observed,
            }
        }
    }

    fn stats(&self) -> SpscBufferStats {
        let read = self.read_index.load(Ordering::Acquire);
        let write = self.write_index.load(Ordering::Acquire);
        SpscBufferStats {
            capacity_samples: self.capacity,
            queued_samples: write.wrapping_sub(read).min(self.capacity),
            dropped_samples: self.dropped_samples.load(Ordering::Relaxed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_slot_cursor_is_independent_of_wrapping_sequence_counters() {
        let (mut producer, mut consumer) = SpscSampleBuffer::new(3).unwrap().split();

        // Move both physical cursors away from slot zero before positioning
        // the monotonic counters at a deterministic machine-word wrap edge.
        producer.try_push(&[10.0, 20.0]).unwrap();
        let mut warmup = [0.0; 2];
        assert_eq!(consumer.try_pop(&mut warmup), 2);
        assert_eq!(warmup, [10.0, 20.0]);

        let near_wrap = usize::MAX - 1;
        producer
            .inner
            .write_index
            .store(near_wrap, Ordering::Relaxed);
        consumer
            .inner
            .read_index
            .store(near_wrap, Ordering::Relaxed);

        producer.try_push(&[1.0, 2.0, 3.0]).unwrap();
        let mut output = [0.0; 3];
        assert_eq!(consumer.try_pop(&mut output), 3);
        assert_eq!(output, [1.0, 2.0, 3.0]);

        // A subsequent partial block proves both bounded cursors kept their
        // position after the sequence counters crossed usize::MAX.
        producer.try_push(&[4.0, 5.0]).unwrap();
        let mut follow_up = [0.0; 2];
        assert_eq!(consumer.try_pop(&mut follow_up), 2);
        assert_eq!(follow_up, [4.0, 5.0]);
    }

    #[test]
    fn dropped_sample_counter_saturates_instead_of_wrapping() {
        let (mut producer, _consumer) = SpscSampleBuffer::new(1).unwrap().split();
        producer.try_push(&[0.0]).unwrap();

        producer
            .inner
            .dropped_samples
            .store(u64::MAX - 1, Ordering::Relaxed);

        assert_eq!(
            producer.try_push(&[1.0, 2.0]),
            Err(SpscWriteError::Full {
                requested: 2,
                available: 0,
            })
        );
        assert_eq!(producer.stats().dropped_samples, u64::MAX);

        assert_eq!(
            producer.try_push(&[3.0]),
            Err(SpscWriteError::Full {
                requested: 1,
                available: 0,
            })
        );
        assert_eq!(producer.stats().dropped_samples, u64::MAX);
    }

    #[test]
    fn reading_samples_clears_released_physical_slots() {
        let (mut producer, mut consumer) = SpscSampleBuffer::new(3).unwrap().split();
        producer.try_push(&[0.25, -0.5, 0.75]).unwrap();

        let mut output = [0.0; 3];
        assert_eq!(consumer.try_pop(&mut output), 3);
        assert_eq!(output, [0.25, -0.5, 0.75]);

        assert!(consumer
            .inner
            .samples
            .iter()
            .all(|sample| sample.load(Ordering::Relaxed) == 0));
    }
}
