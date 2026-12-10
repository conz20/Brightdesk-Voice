#![forbid(unsafe_code)]

//! Safe, bounded primitives for the Brightdesk-Voice audio pipeline.
//!
//! Device I/O is supplied by a platform adapter. Capture callbacks forward
//! mono samples to the SPSC ring; recognition and sample-rate conversion run
//! in the separate worker module.

pub mod buffer;
pub mod capture;
pub mod cpal_adapter;
pub mod device;
pub mod dictation;
pub mod resample;
pub mod speech_rate;
pub mod spsc;
pub mod worker;
