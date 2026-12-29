//! What the kernel lets the worker of `comptime` do (015 FR-004): read the files that the project declares, and no more.
//! Landlock closes the file system, a seccomp filter the network and the processes, and a limit of the process its
//! memory. None of them can be lifted afterwards, and the threads that the process makes have them too.

pub mod filter;
#[cfg(target_os = "linux")]
mod linux;

use std::path::PathBuf;

pub use filter::Denied;

/// What a confined process can do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    /// The files that it can read.
    pub files: Vec<PathBuf>,
    /// The folders whose names it can list, with those inside them.
    pub folders: Vec<PathBuf>,
    /// The bytes of its address space.
    pub memory: u64,
}

/// Confines this process, which has one thread. `denied` ends it when it asks for something it does not have.
///
/// # Errors
///
/// What the kernel lacks, or the call that failed. The process is not to run the code of others then.
#[cfg(target_os = "linux")]
pub fn confine(allowed: &Allowed, denied: fn(Denied) -> !) -> Result<(), String> {
    linux::confine(allowed, denied)
}

/// The same on a system without Landlock.
///
/// # Errors
///
/// Always.
#[cfg(not(target_os = "linux"))]
pub fn confine(_: &Allowed, _: fn(Denied) -> !) -> Result<(), String> {
    Err("this system has neither Landlock nor seccomp, which are of Linux".to_owned())
}
