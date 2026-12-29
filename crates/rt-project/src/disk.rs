//! The files of a project on disk, as the module graph reads them (006 `SourceProvider`).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use rtc_resolve::provider::{Entry, SourceProvider};

/// The file system.
#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

/// A path as the resolver writes it: with `/`, and nothing when it is not UTF-8.
#[must_use]
pub fn text(path: &Path) -> Option<String> {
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
                // The folder says the kind of each entry; only that of a link asks the disk again.
                let kind = entry.file_type().ok()?;
                let is_dir = || fs::metadata(entry.path()).is_ok_and(|found| found.is_dir());
                let dir = kind.is_dir() || (kind.is_symlink() && is_dir());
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

/// The file system with some files changed in memory, each by its path after links. One that the disk does not have yet
/// is a file too.
#[derive(Clone, Debug, Default)]
pub struct Changed(pub BTreeMap<String, Vec<u8>>);

impl SourceProvider for Changed {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned().or_else(|| Disk.read(path))
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        let own = self.0.keys().filter_map(|path| path.strip_prefix(dir)?.strip_prefix('/'));
        let own: BTreeMap<&str, bool> =
            own.map(|rest| rest.split_once('/').map_or((rest, false), |(folder, _)| (folder, true))).collect();
        let on_disk = Disk.entries(dir);
        if on_disk.is_none() && own.is_empty() {
            return None;
        }
        let known = on_disk.unwrap_or_default();
        let is_new = |name: &str| !known.iter().any(|entry| entry.name == name);
        let new = own.into_iter().filter(|(name, _)| is_new(name));
        let new: Vec<Entry> = new.map(|(name, dir)| Entry { name: name.to_owned(), dir }).collect();
        let mut all = [known, new].concat();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Some(all)
    }

    fn real_path(&self, path: &str) -> Option<String> {
        Disk.real_path(path).or_else(|| self.0.contains_key(path).then(|| path.to_owned()))
    }
}

/// What each path gave, the first time it was asked for.
type Answers<T> = Mutex<HashMap<String, Arc<OnceLock<Option<T>>>>>;

/// The files of one check: each folder is listed and each path is followed once, whatever the imports that go through
/// it. It lasts as long as the check, so the next one sees what has changed.
pub struct Once<'a> {
    files: &'a (dyn SourceProvider + Sync),
    entries: Answers<Vec<Entry>>,
    paths: Answers<String>,
}

impl fmt::Debug for Once<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Once").finish_non_exhaustive()
    }
}

impl<'a> Once<'a> {
    /// The files of a check, read through `files`.
    #[must_use]
    pub fn new(files: &'a (dyn SourceProvider + Sync)) -> Self {
        Self { files, entries: Mutex::default(), paths: Mutex::default() }
    }
}

/// The answer to a path. Two threads that ask for the same one wait for it, and those that ask for others do not.
fn once<T: Clone>(answers: &Answers<T>, path: &str, ask: impl FnOnce() -> Option<T>) -> Option<T> {
    let answer = {
        let mut answers = answers.lock().unwrap_or_else(PoisonError::into_inner);
        match answers.get(path) {
            Some(answer) => Arc::clone(answer),
            None => Arc::clone(answers.entry(path.to_owned()).or_default()),
        }
    };
    answer.get_or_init(ask).clone()
}

impl SourceProvider for Once<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.files.read(path)
    }

    fn entries(&self, dir: &str) -> Option<Vec<Entry>> {
        once(&self.entries, dir, || self.files.entries(dir))
    }

    fn real_path(&self, path: &str) -> Option<String> {
        once(&self.paths, path, || self.files.real_path(path))
    }
}
