//! The native part of `rt:fs` (031).
//!
//! The functions of [`ops`] and [`temp`] block. `disk` gives them to a core as futures, through the engine or its blocking
//! pool, and `watching` watches a path; both are of Linux. [`watch`] is the logic of the watcher without system calls: it
//! takes the events of inotify and says what to report and what to watch.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
pub mod disk;
mod error;
pub mod ops;
pub mod temp;
pub mod watch;
#[cfg(target_os = "linux")]
pub mod watching;
mod write;

pub use error::{Error, SystemError};
