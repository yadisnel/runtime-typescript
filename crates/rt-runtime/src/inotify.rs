//! The descriptor by which the kernel tells what happens in some folders, for a program without cores: `rt dev` waits for
//! the changes of a project with it (041 FR-002).

use std::ffi::CString;
use std::io;
use std::os::fd::{AsFd as _, OwnedFd};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use rt_engine::engine::core::posix::FileDesc;

use crate::listen::io_error;

/// The bits of `inotify(7)` that say which events come.
pub mod mask {
    /// The permissions or the times of a file changed.
    pub const ATTRIB: u32 = 0x4;
    /// Whoever wrote a file closed it.
    pub const CLOSE_WRITE: u32 = 0x8;
    /// A name left the folder.
    pub const MOVED_FROM: u32 = 0x40;
    /// A name came to the folder.
    pub const MOVED_TO: u32 = 0x80;
    /// A name was made in the folder.
    pub const CREATE: u32 = 0x100;
    /// A name was removed from the folder.
    pub const DELETE: u32 = 0x200;
}

/// `IN_CLOEXEC`: the processes that this one starts do not have the descriptor.
const CLOSE_ON_EXEC: i32 = 0o2_000_000;

/// The descriptor. Each read of its duplicates waits for an event.
#[derive(Debug)]
pub struct Inotify(FileDesc);

impl Inotify {
    /// A descriptor that watches nothing.
    ///
    /// # Errors
    ///
    /// The system error of `inotify_init1`.
    pub fn new() -> io::Result<Self> {
        FileDesc::inotify_init(CLOSE_ON_EXEC).map(Self).map_err(|error| io_error(&error))
    }

    /// Watches the events `mask` of `path`. A path that is watched keeps its watch, with this mask.
    ///
    /// # Errors
    ///
    /// The system error of `inotify_add_watch`, or a path with a zero byte.
    pub fn add(&self, path: &Path, mask: u32) -> io::Result<()> {
        let path = CString::new(path.as_os_str().as_bytes())?;
        self.0.inotify_add_watch(&path, mask).map(|_| ()).map_err(|error| io_error(&error))
    }

    /// Another descriptor of the same watches.
    ///
    /// # Errors
    ///
    /// The system error of `dup`.
    pub fn try_clone(&self) -> io::Result<OwnedFd> {
        self.0.as_fd().try_clone_to_owned()
    }
}
