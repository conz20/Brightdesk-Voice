#![forbid(unsafe_code)]

//! Safe, bounded primitives for the Brightdesk-Voice audio pipeline.
//!
//! This crate intentionally has no platform audio dependency yet. Device I/O
//! will be added only after the backend and its complete dependency tree pass
//! the repository's licence, security, and offline-build review.

pub mod buffer;
pub mod device;
pub mod resample;
pub mod spsc;
pub mod capture;
