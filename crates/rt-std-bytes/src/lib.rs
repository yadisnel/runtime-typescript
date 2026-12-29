//! The native part of `rt:bytes` (024): the buffers where the engine reads what a `Bytes` then has.
#![deny(unsafe_code)]

mod shared;

pub use shared::Incoming;
