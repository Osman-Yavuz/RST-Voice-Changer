//! Canlı ses: mikrofondan motora, motordan kabloya.
#![forbid(unsafe_code)]

pub mod bridge;
pub mod devices;
pub mod live;
mod resample;
pub mod shared;
mod stream;
