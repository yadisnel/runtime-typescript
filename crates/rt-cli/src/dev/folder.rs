//! The folder with the sockets of an `rt dev`, which only its user can open.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the name of the folder starts with; the number of the process follows.
const PREFIX: &str = "rt-dev-";
const PRIVATE: u32 = 0o700;
/// Another `rt dev` that has just made its folder may not answer yet.
const YOUNG: Duration = Duration::from_secs(60);
/// How many folders of processes with the same number may be left in a minute.
const MAX_LEFT: u32 = 100;

/// The folder, which goes away with this value.
#[derive(Debug)]
pub struct Folder(PathBuf);

impl Folder {
    /// Makes the folder of this process in `parent`, and removes those of the processes that ended without doing it.
    ///
    /// # Errors
    ///
    /// The error of making it.
    pub fn new(parent: &Path) -> io::Result<Self> {
        for entry in fs::read_dir(parent)?.flatten() {
            let is_ours = entry.file_name().to_string_lossy().starts_with(PREFIX);
            let changed = entry.metadata().and_then(|about| about.modified()).ok();
            let is_old = changed.and_then(|at| at.elapsed().ok()).is_some_and(|age| age > YOUNG);
            if is_ours && is_old && UnixStream::connect(entry.path().join(HUB)).is_err() {
                // The folder of another user stays: the system does not let it go.
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        // In a container that starts again this process has the number of the one before, whose folder is still there.
        let mut more = 0;
        loop {
            let path = parent.join(format!("{PREFIX}{}-{more}", std::process::id()));
            match DirBuilder::new().mode(PRIVATE).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists && more < MAX_LEFT => more += 1,
                Err(error) => return Err(error),
            }
        }
    }

    /// The socket where the program finds `rt dev`.
    #[must_use]
    pub fn hub(&self) -> PathBuf {
        self.0.join(HUB)
    }

    /// The socket where a process of the program gives its listeners to the next one.
    #[must_use]
    pub fn handover(&self) -> PathBuf {
        self.0.join("handover")
    }

    /// The socket where the process of a build says that it is ready.
    #[must_use]
    pub fn ready(&self, build: u32) -> PathBuf {
        self.0.join(format!("ready-{build}"))
    }
}

const HUB: &str = "hub";

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::Folder;

    #[test]
    fn the_folder_that_a_process_with_the_same_number_left_is_in_nobodys_way() {
        let parent = std::env::temp_dir().join(format!("rt-folders-{}", std::process::id()));
        std::fs::create_dir_all(&parent).expect("the folder");
        let left = std::mem::ManuallyDrop::new(Folder::new(&parent).expect("a folder"));
        let next = Folder::new(&parent).expect("another folder");
        assert_ne!(left.hub(), next.hub());
        drop(next);
        assert!(left.0.is_dir());
        std::fs::remove_dir_all(&parent).expect("the folder is removed");
    }
}
