//! Folders under the system's temporary directory that go away with the value that names them, also when the work fails.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts the folders of this process, so that no two share a name.
static MADE: AtomicUsize = AtomicUsize::new(0);

/// A folder of its own, removed when it is dropped.
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    /// Makes an empty folder whose name has `tag`.
    ///
    /// # Errors
    ///
    /// When it cannot be made.
    pub fn new(tag: &str) -> Result<Self, String> {
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("rt-{tag}-{}-{number}", std::process::id()));
        // One that a killed process with this number left.
        let _ = std::fs::remove_dir_all(&path);
        crate::ctx(std::fs::create_dir_all(&path), path.display())?;
        Ok(Self(path))
    }

    /// The folder, which stays.
    #[must_use]
    pub fn keep(self) -> PathBuf {
        let path = self.0.clone();
        std::mem::forget(self);
        path
    }
}

impl Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // The system empties its temporary directory in time; a folder that stays is no failure of the work.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::TempDir;

    #[test]
    fn a_folder_lasts_as_long_as_its_value() {
        let one = TempDir::new("temp-test").expect("made");
        let other = TempDir::new("temp-test").expect("made");
        assert_ne!(*one, *other);
        std::fs::write(one.join("file"), "").expect("written");
        let path = one.to_path_buf();
        drop(one);
        assert!(!path.exists() && other.is_dir());
        let kept = other.keep();
        assert!(kept.is_dir());
        std::fs::remove_dir_all(kept).expect("removed");
        assert!(TempDir::new("no/such\0name").is_err());
    }
}
