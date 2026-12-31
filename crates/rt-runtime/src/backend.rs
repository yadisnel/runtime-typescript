//! The choice of the reactor backend: the program's choice, then `RT_REACTOR`, then `io_uring` when
//! `io_uring_setup` works and the kernel is 5.15 or later, else epoll. The probe of the machine is an input, so the
//! choice is made without I/O; `Builder::build` probes on Linux.

use std::fmt;

use crate::Backend;

/// The first kernel release with complete `io_uring` networking.
const MIN_IO_URING_KERNEL: (u32, u32) = (5, 15);

/// What the runtime knows of the kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probe {
    /// The kernel's major and minor release, if it can be read.
    pub kernel: Option<(u32, u32)>,
    /// Whether `io_uring_setup` succeeds.
    pub io_uring: bool,
}

/// The backend the runtime starts with and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The backend.
    pub backend: Backend,
    /// Why, as the log line says it.
    pub reason: String,
}

impl Choice {
    /// The line that the runtime logs once in a program that listens; none for `io_uring`, the usual backend.
    #[must_use]
    pub fn line(&self) -> Option<String> {
        (self.backend != Backend::IoUring).then(|| format!("reactor backend {}: {}", self.backend.name(), self.reason))
    }
}

/// An invalid `RT_REACTOR`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    /// `RT_REACTOR` names no backend.
    Unknown(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Unknown(value) = self;
        write!(f, "RT_REACTOR is `{value}`: use io_uring, epoll or linux-aio")
    }
}

impl std::error::Error for BackendError {}

/// The major and minor release of a kernel release string (`5.15.0-91-generic`).
#[must_use]
pub fn parse_kernel_release(release: &str) -> Option<(u32, u32)> {
    let mut parts = release.trim().split(['.', '-']);
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// Chooses the backend from the program's choice, `RT_REACTOR` and the probe.
///
/// # Errors
///
/// [`BackendError::Unknown`] when `RT_REACTOR` names no backend.
pub fn choose(rt_reactor: Option<&str>, program: Option<Backend>, probe: Probe) -> Result<Choice, BackendError> {
    if let Some(backend) = program {
        return Ok(Choice { backend, reason: "the program asks for it".into() });
    }
    if let Some(value) = rt_reactor {
        let name = value.trim();
        let backend = Backend::ALL
            .into_iter()
            .find(|b| b.name() == name)
            .ok_or_else(|| BackendError::Unknown(name.to_owned()))?;
        return Ok(Choice { backend, reason: "RT_REACTOR asks for it".into() });
    }
    let epoll = |reason: String| Ok(Choice { backend: Backend::Epoll, reason });
    match probe.kernel {
        None => epoll("the kernel version cannot be read".into()),
        Some((major, minor)) if (major, minor) < MIN_IO_URING_KERNEL => {
            let (min_major, min_minor) = MIN_IO_URING_KERNEL;
            epoll(format!("the kernel is {major}.{minor}, older than {min_major}.{min_minor}"))
        }
        Some(_) if !probe.io_uring => {
            epoll("io_uring_setup fails (the kernel lacks it or a seccomp profile blocks it)".into())
        }
        Some(_) => Ok(Choice { backend: Backend::IoUring, reason: "io_uring is available".into() }),
    }
}
