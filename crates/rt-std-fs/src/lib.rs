//! The native part of `rt:fs`.
//!
//! [`calls`] has the operations that `std/fs/` asks for. The functions of [`ops`] and [`temp`] block. `disk` gives them to a
//! core as futures, through the engine or its blocking pool, and `watching` watches a path; both are of Linux. [`watch`] is
//! the logic of the watcher without system calls: it takes the events of inotify and says what to report and what to watch.
#![forbid(unsafe_code)]

mod buffer;
pub mod calls;
mod direct;
#[cfg(target_os = "linux")]
pub mod disk;
mod errno;
mod error;
mod handle;
pub mod ops;
pub mod temp;
mod times;
pub mod watch;
#[cfg(target_os = "linux")]
pub mod watching;
mod way;
mod write;

pub use errno::posix_name;
pub use error::{Error, SystemError};
