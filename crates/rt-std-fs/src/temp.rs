//! Temporary files and folders, which are removed when the program disposes of them or ends (FR-006).

use std::collections::BTreeSet;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::ops::check;

/// Twelve letters and digits, one of 2^60 names.
pub(crate) fn random_name() -> io::Result<String> {
    const CHARS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let bytes: [u8; 12] = rt_random::Source::os().bytes()?;
    Ok(bytes.iter().map(|&b| char::from(CHARS[usize::from(b % 32)])).collect())
}

/// The temporary files and folders of a core that are still there. Dropping it removes them.
#[derive(Debug, Default)]
pub struct Temporaries(BTreeSet<PathBuf>);

impl Temporaries {
    /// Makes a folder that only its owner opens in `parent`, with a name that starts with `prefix`.
    ///
    /// # Errors
    ///
    /// A prefix with a slash or a NUL byte, or the error of the system.
    pub fn folder(&mut self, parent: &Path, prefix: &str) -> Result<PathBuf, Error> {
        self.make(parent, prefix, "", "mkdir", |path| DirBuilder::new().mode(0o700).create(path))
    }

    /// Makes an empty file that only its owner opens in `parent`, with a name that starts with `prefix` and ends with
    /// `suffix`.
    ///
    /// # Errors
    ///
    /// As [`Temporaries::folder`].
    pub fn file(&mut self, parent: &Path, prefix: &str, suffix: &str) -> Result<PathBuf, Error> {
        self.make(parent, prefix, suffix, "openat", |path| {
            OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map(drop)
        })
    }

    fn make(
        &mut self,
        parent: &Path,
        prefix: &str,
        suffix: &str,
        syscall: &'static str,
        create: impl Fn(&Path) -> io::Result<()>,
    ) -> Result<PathBuf, Error> {
        if [prefix, suffix].iter().any(|part| part.contains(['/', '\0'])) {
            return Err(Error::InvalidPath);
        }
        check(parent)?;
        loop {
            let name = random_name().map_err(Error::of("getrandom", parent))?;
            let path = parent.join(format!("{prefix}{name}{suffix}"));
            match create(&path) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(Error::of(syscall, &path)(e)),
                Ok(()) => {
                    self.0.insert(path.clone());
                    return Ok(path);
                }
            }
        }
    }

    /// Adds those of `other`.
    pub(crate) fn join(&mut self, mut other: Self) {
        self.0.append(&mut other.0);
    }

    /// Takes `path` out of these, in a set of its own.
    pub(crate) fn split(&mut self, path: &Path) -> Self {
        Self(self.0.take(path).into_iter().collect())
    }

    /// Removes one of these files or folders with all it has. One that the program already removed or moved is not an
    /// error, nor a path that is not of these.
    ///
    /// # Errors
    ///
    /// The error of the system.
    pub fn remove(&mut self, path: &Path) -> Result<(), Error> {
        if self.0.remove(path) { remove(path).map_err(Error::of("unlink", path)) } else { Ok(()) }
    }
}

impl Drop for Temporaries {
    fn drop(&mut self) {
        for path in &self.0 {
            // The program is ending and has nobody to tell; the system empties its temporary folder.
            let _ = remove(path);
        }
    }
}

fn remove(path: &Path) -> io::Result<()> {
    let removed = match fs::symlink_metadata(path) {
        Ok(info) if info.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) => Err(e),
    };
    removed.or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}
