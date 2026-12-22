//! A folder for the tests that write.

/// A folder of a test, removed at its end.
pub struct Folder(pub std::path::PathBuf);

impl Folder {
    /// A new folder whose name has `name`.
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rt-std-fs-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a folder");
        Self(path.canonicalize().expect("the folder"))
    }

    /// A path inside.
    pub fn at(&self, path: &str) -> std::path::PathBuf {
        self.0.join(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("the folder of the test");
    }
}
