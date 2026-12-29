//! The errors of the file operations.

use std::fmt;
use std::io;
use std::path::Path;

use crate::errno::posix_name;

/// Why an operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A path with a NUL byte or without bytes: a `TypeError`.
    InvalidPath,
    /// An attempt to remove the root of the file system, the working folder or one above it: an `FsError` with this path.
    UnsafeRemove(String),
    /// An error of the system: an `FsError`.
    System(SystemError),
}

/// What the class `FsError` has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemError {
    /// The number of the error, or zero when the error is not one of the system.
    pub errno: i32,
    /// The system call.
    pub syscall: &'static str,
    /// The path, as the program gave it.
    pub path: String,
}

impl Error {
    /// The stable code of the error in the program.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Error::InvalidPath => "ERR_INVALID_PATH",
            Error::UnsafeRemove(_) => "ERR_FS_UNSAFE_REMOVE",
            Error::System(e) => posix_name(e.errno),
        }
    }

    /// What makes the error of `syscall` on `path` from the one of the system.
    pub fn of(syscall: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Error {
        move |e| Error::system(e.raw_os_error().unwrap_or(0), syscall, path)
    }

    /// The error `errno` of `syscall` on `path`.
    #[must_use]
    pub fn system(errno: i32, syscall: &'static str, path: &Path) -> Error {
        Error::System(SystemError { errno, syscall, path: path.to_string_lossy().into_owned() })
    }

    /// A call that the blocking pool did not take, or did not end.
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn of_pool(error: &rt_runtime::BlockingError, path: &Path) -> Error {
        const EAGAIN: i32 = 11;
        let errno = if *error == rt_runtime::BlockingError::QueueFull { EAGAIN } else { 0 };
        Error::system(errno, "clone", path)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidPath => f.write_str("a path is empty or has a NUL byte"),
            Error::UnsafeRemove(path) => write!(f, "the root and the working folder are not removed: {path}"),
            Error::System(e) => write!(f, "{}: {} {}", posix_name(e.errno), e.syscall, e.path),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_say_what_failed_and_where() {
        let error = Error::of("open", Path::new("/a/b"))(io::Error::from_raw_os_error(2));
        assert_eq!((error.code(), error.to_string().as_str()), ("ENOENT", "ENOENT: open /a/b"));
        let error = Error::of("read", Path::new("a"))(io::Error::other("no number"));
        assert_eq!(error.code(), "EIO");
        assert_eq!(Error::InvalidPath.code(), "ERR_INVALID_PATH");
        assert_eq!(Error::InvalidPath.to_string(), "a path is empty or has a NUL byte");
        let error = Error::UnsafeRemove("/".to_owned());
        assert_eq!(error.code(), "ERR_FS_UNSAFE_REMOVE");
        assert_eq!(error.to_string(), "the root and the working folder are not removed: /");
    }
}
