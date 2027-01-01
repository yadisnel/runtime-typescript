//! The packages on this machine: those of the cache of the user, one folder for each checksum, and those that
//! `rt vendor` leaves in a project.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, io};

use crate::archive::{CHECKSUM, Files, tree_checksum};

/// The file with the checksums of a stored package.
const MARK: &str = ".rt-package";

/// The cache that every project of the user shares: `rt` in `XDG_CACHE_HOME`, or in `~/.cache`.
#[must_use]
pub fn user_cache() -> Option<PathBuf> {
    let folder = |name: &str| env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let base = folder("XDG_CACHE_HOME").or_else(|| Some(folder("HOME")?.join(".cache")))?;
    Some(base.join("rt"))
}

/// The folder of a package in the cache.
#[must_use]
pub fn folder(cache: &Path, checksum: &str) -> PathBuf {
    cache.join("packages").join(checksum.strip_prefix(CHECKSUM).unwrap_or(checksum))
}

/// The files of a folder that is a package, without the mark of the store.
///
/// # Errors
///
/// When one cannot be read, or its name is not UTF-8. A link is an error too: no stored package has one.
pub fn files(folder: &Path) -> io::Result<Files> {
    let mut out = Files::new();
    add(folder, "", &mut out)?;
    out.remove(MARK);
    Ok(out)
}

fn add(folder: &Path, prefix: &str, out: &mut Files) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let wrong = |why: &str| io::Error::other(format!("`{}` {why}", entry.path().display()));
        let name = entry.file_name().into_string().map_err(|_| wrong("has a name that is not UTF-8"))?;
        let (path, kind) = (format!("{prefix}{name}"), entry.file_type()?);
        if kind.is_dir() {
            add(&entry.path(), &format!("{path}/"), out)?;
        } else if kind.is_file() {
            out.insert(path, fs::read(entry.path())?);
        } else {
            return Err(wrong("is not a file"));
        }
    }
    Ok(())
}

/// Whether a folder has only packages of the store, or nothing. The packages of a scope are in a folder of theirs.
#[must_use]
pub fn is_vendor(folder: &Path) -> bool {
    let Ok(entries) = fs::read_dir(folder) else { return !folder.exists() };
    entries.flatten().all(|entry| {
        let (path, is_scope) = (entry.path(), entry.file_name().to_string_lossy().starts_with('@'));
        path.join(MARK).is_file() || (is_scope && path.is_dir() && is_vendor(&path))
    })
}

/// The mark of a package: the checksum of the lock, and that of the tree.
fn mark(checksum: &str, tree: &str) -> String {
    format!("{checksum}\n{tree}\n")
}

/// Whether a folder has the package of a checksum, whole and as it was stored.
#[must_use]
pub fn holds(folder: &Path, checksum: &str) -> bool {
    let read = || Some((fs::read_to_string(folder.join(MARK)).ok()?, files(folder).ok()?));
    read().is_some_and(|(given, files)| given == mark(checksum, &tree_checksum(&files)))
}

/// Stores a package in a folder, whole or not at all, in the place of what was there.
///
/// # Errors
///
/// When a file cannot be written.
pub fn put(folder: &Path, checksum: &str, files: &Files) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let new = folder.with_file_name(format!(".{name}.{}.{number}", std::process::id()));
    let written = write(&new, checksum, files).and_then(|()| swap(&new, folder, checksum));
    if written.is_err() {
        // The error of the write is the one to tell; the folder may not even exist.
        let _ = fs::remove_dir_all(&new);
    }
    written
}

fn write(new: &Path, checksum: &str, files: &Files) -> io::Result<()> {
    fs::create_dir_all(new)?;
    for (path, content) in files {
        let path = new.join(path);
        fs::create_dir_all(path.parent().unwrap_or(new))?;
        fs::write(path, content)?;
    }
    // A package that was a folder of the store brings a mark of its own, which is not read again.
    let own: Files =
        files.iter().filter(|(path, _)| *path != MARK).map(|(path, bytes)| (path.clone(), bytes.clone())).collect();
    fs::write(new.join(MARK), mark(checksum, &tree_checksum(&own)))
}

/// Puts the new folder in its place.
fn swap(new: &Path, folder: &Path, checksum: &str) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    match fs::rename(new, folder) {
        // Another process has just stored the same package.
        Err(_) if holds(folder, checksum) => fs::remove_dir_all(new),
        other => other,
    }
}
