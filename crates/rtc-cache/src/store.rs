//! The files of the cache. Several builds may use one cache at once: an entry
//! appears whole, by a rename, and each one ends with the checksum of its content, which every read checks.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use crate::key::Key;

/// The version of the layout. Another version reads and writes in another folder.
pub const VERSION: u32 = 1;
/// The start of the name of a file that is being written.
pub(crate) const WRITING: &str = ".writing-";
const CHECKSUM: usize = 32;
const LOCK_FILE: &str = "link.lock";
/// How many files this process began to write, in any cache: with its id, it gives each one a name of its own.
static WRITTEN: AtomicU64 = AtomicU64::new(0);

/// What an entry is, which gives its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind<'a> {
    /// The record of the last build with a manifest and its options.
    Build,
    /// The summary of what the parser gives.
    Parse,
    /// The summary of what the checker gives, with the interface of the module.
    Check,
    /// The typed IR, the facts of the module and the lowered IR.
    Ir,
    /// The results of the calls of `comptime` of a package.
    Comptime,
    /// An image that a build made from one of the project.
    Asset,
    /// The object code.
    Object {
        /// The code generator.
        backend: &'a str,
        /// The target.
        target: &'a str,
    },
}

impl Kind<'_> {
    fn folder(self) -> PathBuf {
        match self {
            Self::Build => PathBuf::from("build"),
            Self::Parse => PathBuf::from("parse"),
            Self::Check => PathBuf::from("check"),
            Self::Ir => PathBuf::from("ir"),
            Self::Comptime => PathBuf::from("comptime"),
            Self::Asset => PathBuf::from("asset"),
            Self::Object { backend, target } => Path::new("obj").join(backend).join(target),
        }
    }

    const fn extension(self) -> &'static str {
        match self {
            Self::Object { .. } => "o",
            _ => "bin",
        }
    }
}

/// What the cache has for a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The content.
    Entry(Vec<u8>),
    /// Nothing.
    Missing,
    /// A file whose content was not the one written. It is removed; the build warns and makes the entry again.
    Damaged(PathBuf),
}

/// A cache.
#[derive(Debug)]
pub struct Store {
    /// Its folder, with those of every version.
    root: PathBuf,
    hits: AtomicU64,
    misses: AtomicU64,
}

/// The right to link in a project, which one build has at a time. It ends when it is dropped.
#[derive(Debug)]
pub struct LinkLock {
    _file: File,
}

impl Store {
    /// The cache in a folder, which need not exist.
    #[must_use]
    pub const fn new(root: PathBuf) -> Self {
        Self { root, hits: AtomicU64::new(0), misses: AtomicU64::new(0) }
    }

    /// The folder of the cache.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn version(&self) -> PathBuf {
        self.root.join(format!("v{VERSION}"))
    }

    /// The file of an entry.
    #[must_use]
    pub fn path(&self, kind: Kind<'_>, key: &Key) -> PathBuf {
        self.version().join(kind.folder()).join(format!("{key}.{}", kind.extension()))
    }

    /// Reads an entry, and marks it as used now for [`trim`](Self::trim).
    pub fn get(&self, kind: Kind<'_>, key: &Key) -> Found {
        let found = read(self.path(kind, key));
        let count = if matches!(found, Found::Entry(_)) { &self.hits } else { &self.misses };
        count.fetch_add(1, Ordering::Relaxed);
        found
    }

    /// Writes an entry. Whoever reads meanwhile finds nothing, the entry before it, or this one.
    ///
    /// # Errors
    ///
    /// A folder or a file that cannot be written. The build goes on without the entry.
    pub fn put(&self, kind: Kind<'_>, key: &Key, content: &[u8]) -> io::Result<()> {
        appear(&self.path(kind, key), &[content, &rt_blake3::hash(content)])
    }

    /// Takes a file of another cache, with its path in the folder of that one. Gives whether it is an entry of this
    /// version of the layout that is whole and was not here.
    ///
    /// # Errors
    ///
    /// A folder or a file that cannot be written.
    pub fn take(&self, path: &str, bytes: &[u8]) -> io::Result<bool> {
        let (own, place) = (self.version(), self.root.join(path));
        let is_inside = Path::new(path).components().all(|part| matches!(part, Component::Normal(_)));
        let is_entry = is_inside && place.starts_with(own) && is_whole(bytes);
        if !is_entry || place.exists() {
            return Ok(false);
        }
        appear(&place, &[bytes]).map(|()| true)
    }

    /// The folder of the files that only the link of a kind of build reads. The build that holds
    /// [`lock_link`](Self::lock_link) writes them.
    #[must_use]
    pub fn link_folder(&self, target: &str, mode: &str) -> PathBuf {
        self.links().join(target).join(mode)
    }

    /// The folder of every [`link_folder`](Self::link_folder).
    pub(crate) fn links(&self) -> PathBuf {
        self.version().join("link")
    }

    /// Waits until no other build links with this cache, and keeps the others waiting meanwhile. If its process ends
    /// without dropping it, the system releases it.
    ///
    /// # Errors
    ///
    /// A folder that cannot be written.
    pub fn lock_link(&self) -> io::Result<LinkLock> {
        let folder = self.version();
        fs::create_dir_all(&folder)?;
        let file = File::options().create(true).truncate(false).write(true).open(folder.join(LOCK_FILE))?;
        file.lock()?;
        Ok(LinkLock { _file: file })
    }

    /// How many reads gave an entry and how many did not, since this value was made.
    #[must_use]
    pub fn counts(&self) -> (u64, u64) {
        (self.hits.load(Ordering::Relaxed), self.misses.load(Ordering::Relaxed))
    }
}

fn read(path: PathBuf) -> Found {
    // Without a file that can be read the build does the work again.
    let Ok(bytes) = fs::read(&path) else { return Found::Missing };
    let Some(content) = content(bytes) else {
        // Another build may have removed it or written it again; both are right.
        let _ = fs::remove_file(&path);
        return Found::Damaged(path);
    };
    // An entry that cannot be marked is only trimmed sooner.
    let _ = File::options().write(true).open(&path).and_then(|file| file.set_modified(SystemTime::now()));
    Found::Entry(content)
}

/// Writes a file with these parts, which appears whole in its place.
fn appear(place: &Path, parts: &[&[u8]]) -> io::Result<()> {
    let folder = place.parent().unwrap_or(place);
    fs::create_dir_all(folder)?;
    let number = WRITTEN.fetch_add(1, Ordering::Relaxed);
    let name = place.file_name().unwrap_or_default().to_string_lossy();
    let writing = folder.join(format!("{WRITING}{}-{number}-{name}", std::process::id()));
    let write = |mut file: File| parts.iter().try_for_each(|part| file.write_all(part));
    let written = File::create_new(&writing).and_then(write).and_then(|()| fs::rename(&writing, place));
    if written.is_err() {
        // The error of the write is the one to tell.
        let _ = fs::remove_file(&writing);
    }
    written
}

/// Whether some bytes end with the checksum of the others.
fn is_whole(bytes: &[u8]) -> bool {
    bytes.split_last_chunk::<CHECKSUM>().is_some_and(|(content, checksum)| rt_blake3::hash(content)[..] == checksum[..])
}

/// The content of a file, without its checksum, when it is right.
fn content(mut bytes: Vec<u8>) -> Option<Vec<u8>> {
    let is_whole = is_whole(&bytes);
    bytes.truncate(bytes.len().saturating_sub(CHECKSUM));
    is_whole.then_some(bytes)
}
