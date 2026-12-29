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
        let path = parent.join(format!("{PREFIX}{}", std::process::id()));
        DirBuilder::new().mode(PRIVATE).create(&path)?;
        Ok(Self(path))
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
