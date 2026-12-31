//! Writing a whole file in three steps, so that the bytes can go through the engine: [`Writing::start`] opens the file,
//! the caller writes the bytes, and [`Writing::finish`] sends them to the disk and puts them in place.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::ops::{WriteOptions, check};
use crate::temp::random_name;

/// The permissions of a new file, before the mask of the process.
const NEW_FILE: u32 = 0o666;
/// Those of the new content of a file until it has the ones that the file had.
const PRIVATE: u32 = 0o600;
/// How many links the system follows in a path.
const MAX_LINKS: usize = 40;

/// A file that is being written.
#[derive(Debug)]
pub(crate) struct Writing {
    pub(crate) file: File,
    path: PathBuf,
    sync: bool,
    replacement: Option<Replacement>,
}

/// The temporary file that takes the place of another. Dropping it removes the file.
#[derive(Debug)]
struct Replacement {
    temporary: PathBuf,
    target: PathBuf,
    folder: PathBuf,
}

impl Drop for Replacement {
    fn drop(&mut self) {
        // After the rename it is not there. In a write that failed, the error of the write is the one to report.
        let _ = fs::remove_file(&self.temporary);
    }
}

impl Writing {
    /// Opens `path`, or a temporary file beside it when the write is atomic.
    pub(crate) fn start(path: &Path, how: WriteOptions) -> Result<Self, Error> {
        check(path)?;
        if how.atomic {
            return Self::beside(path, how);
        }
        let mut options = OpenOptions::new();
        options.create(true).mode(how.mode.unwrap_or(NEW_FILE));
        if how.append {
            options.append(true)
        } else {
            options.write(true).truncate(true)
        };
        let file = options.open(path).map_err(Error::of("openat", path))?;
        Ok(Writing { file, path: path.to_path_buf(), sync: how.sync, replacement: None })
    }

    /// A link is followed: the file it names is the one that changes, or the one that is made. Without a mode the file
    /// keeps the one it had.
    fn beside(path: &Path, how: WriteOptions) -> Result<Self, Error> {
        let target = target_of(path).map_err(Error::of("openat", path))?;
        let had = fs::metadata(&target).ok().map(|info| info.permissions());
        let folder = match target.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let mode = how.mode.unwrap_or(if had.is_some() { PRIVATE } else { NEW_FILE });
        let (temporary, mut file) = create_beside(&folder, mode).map_err(Error::of("openat", path))?;
        let replacement = Replacement { temporary, target, folder };
        if let Some(permissions) = had.filter(|_| how.mode.is_none()) {
            file.set_permissions(permissions).map_err(Error::of("fchmod", path))?;
        }
        // The new file is the old content and the addition.
        if how.append {
            copy_old(&replacement.target, &mut file, path)?;
        }
        Ok(Writing { file, path: path.to_path_buf(), sync: true, replacement: Some(replacement) })
    }

    /// Writes `data` and ends.
    pub(crate) fn all(mut self, data: &[u8]) -> Result<(), Error> {
        self.file.write_all(data).map_err(Error::of("write", &self.path))?;
        self.finish()
    }

    /// Ends the write once the file has its bytes.
    pub(crate) fn finish(self) -> Result<(), Error> {
        if self.sync {
            self.file.sync_all().map_err(Error::of("fsync", &self.path))?;
        }
        let Some(replacement) = &self.replacement else { return Ok(()) };
        fs::rename(&replacement.temporary, &replacement.target).map_err(Error::of("rename", &self.path))?;
        let folder = File::open(&replacement.folder);
        folder.and_then(|folder| folder.sync_all()).map_err(Error::of("fsync", &self.path))
    }
}

/// The path that the links of `path` lead to, also when nothing is there.
fn target_of(path: &Path) -> io::Result<PathBuf> {
    let mut target = path.to_path_buf();
    let mut last = None;
    for _ in 0..MAX_LINKS {
        match fs::canonicalize(&target) {
            Ok(real) => return Ok(real),
            Err(e) => last = Some(e),
        }
        let Ok(named) = fs::read_link(&target) else { return Ok(target) };
        target = target.parent().unwrap_or(Path::new("")).join(named);
    }
    Err(last.unwrap_or_else(|| io::ErrorKind::NotFound.into()))
}

fn copy_old(target: &Path, file: &mut File, path: &Path) -> Result<(), Error> {
    match File::open(target) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::of("openat", path)(e)),
        Ok(mut old) => io::copy(&mut old, file).map(drop).map_err(Error::of("read", path)),
    }
}

/// A new file whose writes go to its end, as those of a file that is added to.
fn create_beside(folder: &Path, mode: u32) -> io::Result<(PathBuf, File)> {
    loop {
        let path = folder.join(format!(".{}.tmp", random_name()?));
        match OpenOptions::new().append(true).create_new(true).mode(mode).open(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            opened => return opened.map(|file| (path, file)),
        }
    }
}
