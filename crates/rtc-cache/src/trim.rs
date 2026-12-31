//! Keeping a cache under a size: the entries used least recently go first, whatever their version.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::store::{Store, WRITING};

/// The size of a cache when the manifest does not say another.
pub const DEFAULT_MAX_SIZE: u64 = 10 << 30;
/// After this long, a file that was being written is of a build that was killed.
const ABANDONED: Duration = Duration::from_hours(1);

/// What a trim removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trimmed {
    /// How many files.
    pub files: u64,
    /// Their bytes.
    pub bytes: u64,
}

struct Entry {
    used: SystemTime,
    path: PathBuf,
    bytes: u64,
}

impl Store {
    /// Removes the entries used least recently until the rest take `max` bytes or less, and what killed builds left half
    /// written. A build that wanted a removed entry makes it again.
    pub fn trim(&self, max: u64) -> Trimmed {
        let mut found = Vec::new();
        files(self.root(), &mut found);
        kept_under(max, found)
    }

    /// The same for the cache of a project, whose folder also has what the last link left and the executables of `rt dev`:
    /// those stay, and their bytes do not count.
    pub fn trim_entries(&self, max: u64) -> Trimmed {
        let mut found = Vec::new();
        for version in fs::read_dir(self.root()).into_iter().flatten().flatten().filter(is_version) {
            files(&version.path(), &mut found);
        }
        let linked = self.links();
        found.retain(|entry| !entry.path.starts_with(&linked));
        kept_under(max, found)
    }
}

/// Removes the files of `found` as [`Store::trim`] says.
fn kept_under(max: u64, found: Vec<Entry>) -> Trimmed {
    let (writing, mut entries): (Vec<Entry>, Vec<Entry>) = found.into_iter().partition(is_writing);
    let now = SystemTime::now();
    let mut trimmed = Trimmed::default();
    // A time in the future is of a clock that was wrong: the file is not taken for an old one.
    for entry in writing.iter().filter(|entry| now.duration_since(entry.used).is_ok_and(|age| age > ABANDONED)) {
        trimmed.remove(entry);
    }
    entries.sort_by(|a, b| (a.used, &a.path).cmp(&(b.used, &b.path)));
    let mut total: u64 = entries.iter().map(|entry| entry.bytes).sum();
    for entry in &entries {
        if total <= max {
            break;
        }
        total -= entry.bytes;
        trimmed.remove(entry);
    }
    trimmed
}

/// Whether a folder of a cache is the one of a version of the layout, such as `v1`.
fn is_version(folder: &fs::DirEntry) -> bool {
    let name = folder.file_name();
    name.to_str().and_then(|name| name.strip_prefix('v')).is_some_and(|number| number.parse::<u32>().is_ok())
}

impl Trimmed {
    fn remove(&mut self, entry: &Entry) {
        // Another build that trims at once may have removed it: then it is not counted twice.
        if fs::remove_file(&entry.path).is_ok() {
            self.files += 1;
            self.bytes += entry.bytes;
        }
    }
}

fn is_writing(entry: &Entry) -> bool {
    entry.path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(WRITING))
}

/// The files under a folder that hold entries, or were to hold them.
fn files(folder: &Path, out: &mut Vec<Entry>) {
    for found in fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, Ok(about)) = (found.path(), found.metadata()) else { continue };
        if about.is_dir() {
            files(&path, out);
        } else if about.is_file() && path.extension().is_none_or(|extension| extension != "lock") {
            let used = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            out.push(Entry { used, path, bytes: about.len() });
        }
    }
}
