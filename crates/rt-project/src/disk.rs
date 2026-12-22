//! The files of a project on disk, as the module graph reads them (006 `SourceProvider`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rtc_resolve::provider::{Entry, SourceProvider};

/// The file system.
#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

/// A path as the resolver writes it: with `/`, and nothing when it is not UTF-8.
pub(crate) fn text(path: &Path) -> Option<String> {
    path.to_str().map(str::to_owned)
}

impl SourceProvider for Disk {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(path).ok()
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        let mut found: Vec<Entry> = fs::read_dir(dir)
            .ok()?
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().to_str()?.to_owned();
                // `metadata` of the path follows links; that of the entry does not.
                let dir = fs::metadata(entry.path()).is_ok_and(|found| found.is_dir());
                Some(Entry { name, dir })
            })
            .collect();
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Some(found)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        text(&fs::canonicalize(path).ok()?)
    }
}

/// The file system with some files changed in memory, each by its path after links.
#[derive(Clone, Debug, Default)]
pub struct Changed(pub BTreeMap<String, Vec<u8>>);

impl SourceProvider for Changed {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned().or_else(|| Disk.read(path))
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        Disk.entries(dir)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        Disk.real_path(path)
    }
}
