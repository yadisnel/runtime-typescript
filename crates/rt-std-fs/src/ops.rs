//! The operations on paths and whole files. Each one is a call that may block.

use std::fs::{self, DirBuilder, File, FileTimes, Metadata, OpenOptions, Permissions};
use std::io::{self, Read as _};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use crate::error::Error;
use crate::write::Writing;

/// Refuses the paths that the system cannot take.
pub(crate) fn check(path: &Path) -> Result<(), Error> {
    let bytes = path.as_os_str().as_encoded_bytes();
    if bytes.is_empty() || bytes.contains(&0) { Err(Error::InvalidPath) } else { Ok(()) }
}

/// What a path names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A regular file.
    File,
    /// A folder.
    Folder,
    /// A symbolic link.
    Link,
    /// A socket, a pipe or a device.
    Other,
}

impl From<fs::FileType> for Kind {
    fn from(kind: fs::FileType) -> Self {
        if kind.is_file() {
            Kind::File
        } else if kind.is_dir() {
            Kind::Folder
        } else if kind.is_symlink() {
            Kind::Link
        } else {
            debug_assert!(kind.is_socket() || kind.is_fifo() || kind.is_block_device() || kind.is_char_device());
            Kind::Other
        }
    }
}

/// A time as nanoseconds since the epoch.
pub type Nanoseconds = i128;

const SECOND: Nanoseconds = 1_000_000_000;

/// What the system knows of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    /// The size in bytes.
    pub size: u64,
    /// What it is.
    pub kind: Kind,
    /// The permissions, without the type of the file.
    pub mode: u32,
    /// The last change of the content.
    pub modified: Nanoseconds,
    /// The last read.
    pub accessed: Nanoseconds,
    /// The last change of the content or of what the system knows.
    pub changed: Nanoseconds,
    /// The creation, on the file systems that keep it.
    pub created: Option<Nanoseconds>,
    /// The owner.
    pub user: u32,
    /// The group.
    pub group: u32,
    /// The number of the file in its file system.
    pub inode: u64,
    /// The file system.
    pub device: u64,
    /// The count of names.
    pub links: u64,
}

impl From<Metadata> for Info {
    fn from(data: Metadata) -> Self {
        let time = |seconds: i64, rest: i64| Nanoseconds::from(seconds) * SECOND + Nanoseconds::from(rest);
        Info {
            size: data.len(),
            kind: data.file_type().into(),
            mode: data.mode() & 0o7777,
            modified: time(data.mtime(), data.mtime_nsec()),
            accessed: time(data.atime(), data.atime_nsec()),
            changed: time(data.ctime(), data.ctime_nsec()),
            created: data.created().ok().map(since_epoch),
            user: data.uid(),
            group: data.gid(),
            inode: data.ino(),
            device: data.dev(),
            links: data.nlink(),
        }
    }
}

fn since_epoch(time: SystemTime) -> Nanoseconds {
    let signed = |nanoseconds: u128| Nanoseconds::try_from(nanoseconds).unwrap_or(Nanoseconds::MAX);
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => signed(after.as_nanos()),
        Err(before) => -signed(before.duration().as_nanos()),
    }
}

/// The time at `nanoseconds`, or nothing outside the range of the system.
fn system_time(nanoseconds: Nanoseconds) -> Option<SystemTime> {
    let seconds = u64::try_from(nanoseconds.div_euclid(SECOND).unsigned_abs()).ok()?;
    let rest = u32::try_from(nanoseconds.rem_euclid(SECOND)).ok()?;
    let whole = std::time::Duration::from_secs(seconds);
    let start = if nanoseconds < 0 {
        SystemTime::UNIX_EPOCH.checked_sub(whole)?
    } else {
        SystemTime::UNIX_EPOCH.checked_add(whole)?
    };
    start.checked_add(std::time::Duration::from_nanos(rest.into()))
}

/// The content of a file.
///
/// # Errors
///
/// The error of the system, `EISDIR` for a folder.
pub fn read(path: &Path) -> Result<Vec<u8>, Error> {
    check(path)?;
    let mut data = Vec::new();
    let mut file = File::open(path).map_err(Error::of("openat", path))?;
    file.read_to_end(&mut data).map_err(Error::of("read", path))?;
    Ok(data)
}

/// How [`write`] writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WriteOptions {
    /// The permissions of a new file, before the mask of the process.
    pub mode: Option<u32>,
    /// Adds to the end of the file.
    pub append: bool,
    /// Puts the whole content in place at once.
    pub atomic: bool,
    /// Waits until the content is on the disk.
    pub sync: bool,
}

/// Writes a file, which is made when it is not there.
///
/// # Errors
///
/// The error of the system.
pub fn write(path: &Path, data: &[u8], how: WriteOptions) -> Result<(), Error> {
    Writing::start(path, how)?.all(data)
}

/// Whether the path names something. A link to nothing does not.
///
/// # Errors
///
/// An error of the system that leaves the question open, as `EACCES`.
pub fn exists(path: &Path) -> Result<bool, Error> {
    check(path)?;
    path.try_exists().map_err(Error::of("stat", path))
}

/// What the system knows of the file that `path` names, through its links.
///
/// # Errors
///
/// The error of the system.
pub fn stat(path: &Path) -> Result<Info, Error> {
    check(path)?;
    fs::metadata(path).map(Info::from).map_err(Error::of("stat", path))
}

/// What the system knows of `path`, also when it is a link.
///
/// # Errors
///
/// The error of the system.
pub fn lstat(path: &Path) -> Result<Info, Error> {
    check(path)?;
    fs::symlink_metadata(path).map(Info::from).map_err(Error::of("lstat", path))
}

/// One name of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The name.
    pub name: String,
    /// The path: that of the folder and the name.
    pub path: PathBuf,
    /// What it is, without following a link.
    pub kind: Kind,
}

/// Goes over a folder in batches, each one a call that may block. It does not follow links to folders.
#[derive(Debug)]
pub struct Walk {
    recursive: bool,
    open: Option<(PathBuf, fs::ReadDir)>,
    /// The folders that are left.
    waiting: Vec<PathBuf>,
}

impl Walk {
    /// Opens the folder.
    ///
    /// # Errors
    ///
    /// The error of the system.
    pub fn new(path: &Path, recursive: bool) -> Result<Self, Error> {
        check(path)?;
        let open = fs::read_dir(path).map_err(Error::of("openat", path))?;
        Ok(Self { recursive, open: Some((path.to_path_buf(), open)), waiting: Vec::new() })
    }

    /// Up to `limit` entries in the order of the system, or none at the end.
    ///
    /// # Errors
    ///
    /// The error of the system. A folder that disappears before its turn is not one.
    pub fn next_batch(&mut self, limit: usize) -> Result<Vec<Entry>, Error> {
        let mut batch = Vec::new();
        while batch.len() < limit {
            let Some((folder, entries)) = &mut self.open else { break };
            match entries.next() {
                Some(entry) => {
                    let found = entry.and_then(|entry| Ok((entry.file_name(), entry.path(), entry.file_type()?)));
                    let (name, path, kind) = found.map_err(Error::of("readdir", folder))?;
                    if self.recursive && kind.is_dir() {
                        self.waiting.push(path.clone());
                    }
                    batch.push(Entry { name: name.to_string_lossy().into_owned(), path, kind: kind.into() });
                }
                None => self.open = self.next_folder()?,
            }
        }
        Ok(batch)
    }

    fn next_folder(&mut self) -> Result<Option<(PathBuf, fs::ReadDir)>, Error> {
        while let Some(folder) = self.waiting.pop() {
            match fs::read_dir(&folder) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::of("openat", &folder)(e)),
                Ok(entries) => return Ok(Some((folder, entries))),
            }
        }
        Ok(None)
    }
}

/// Makes a folder, with those above it when `recursive`, and then one that is already there is not an error.
///
/// # Errors
///
/// The error of the system.
pub fn make_folder(path: &Path, recursive: bool, mode: Option<u32>) -> Result<(), Error> {
    check(path)?;
    let mut builder = DirBuilder::new();
    builder.recursive(recursive).mode(mode.unwrap_or(0o777)).create(path).map_err(Error::of("mkdir", path))
}

/// How [`remove`] removes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoveOptions {
    /// Removes a folder with all it has.
    pub recursive: bool,
    /// A path that is not there is not an error.
    pub force: bool,
}

/// Removes a file, a link or a folder. A link is removed, never what it names.
///
/// # Errors
///
/// [`Error::UnsafeRemove`] for the root of the file system, for `project` and for the folders above it; or the error of the
/// system.
pub fn remove(path: &Path, how: RemoveOptions, project: Option<&Path>) -> Result<(), Error> {
    check(path)?;
    let info = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound && how.force => return Ok(()),
        info => info.map_err(Error::of("lstat", path))?,
    };
    if !info.is_dir() {
        return fs::remove_file(path).map_err(Error::of("unlink", path));
    }
    let real = fs::canonicalize(path).map_err(Error::of("realpath", path))?;
    let project = project.map(|project| fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf()));
    if real.parent().is_none() || project.is_some_and(|project| project.starts_with(&real)) {
        return Err(Error::UnsafeRemove(path.to_string_lossy().into_owned()));
    }
    let removed = if how.recursive { fs::remove_dir_all(path) } else { fs::remove_dir(path) };
    removed.map_err(Error::of("rmdir", path))
}

/// Gives a file or a folder another path.
///
/// # Errors
///
/// The error of the system, `EXDEV` between two file systems.
pub fn rename(from: &Path, to: &Path) -> Result<(), Error> {
    check(from)?;
    check(to)?;
    fs::rename(from, to).map_err(Error::of("rename", from))
}

/// How [`copy`] copies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CopyOptions {
    /// Copies a folder with all it has.
    pub recursive: bool,
    /// Replaces the files that are there.
    pub overwrite: bool,
}

/// Copies a file with its permissions, or a folder. The links inside a folder are copied as links.
///
/// # Errors
///
/// `EISDIR` for a folder without `recursive`, `EINVAL` for a folder into itself, `EEXIST` for a file that is there without
/// `overwrite`, or the error of the system.
pub fn copy(from: &Path, to: &Path, how: CopyOptions) -> Result<(), Error> {
    check(from)?;
    check(to)?;
    let info = fs::metadata(from).map_err(Error::of("stat", from))?;
    if !info.is_dir() {
        return copy_file(from, to, how.overwrite);
    }
    if !how.recursive {
        return Err(refused(EISDIR, "copy_file_range", from));
    }
    if is_inside(from, to).map_err(Error::of("realpath", from))? {
        return Err(refused(EINVAL, "copy_file_range", to));
    }
    copy_folder(from, to, how.overwrite)
}

/// The numbers of two errors, the same on every system.
const EISDIR: i32 = 21;
const EINVAL: i32 = 22;

fn refused(errno: i32, syscall: &'static str, path: &Path) -> Error {
    Error::of(syscall, path)(io::Error::from_raw_os_error(errno))
}

/// Whether `to`, which may not be there, is `folder` or is inside it.
fn is_inside(folder: &Path, to: &Path) -> io::Result<bool> {
    let folder = fs::canonicalize(folder)?;
    let there = std::path::absolute(to)?;
    let real = there.ancestors().find_map(|above| fs::canonicalize(above).ok());
    Ok(real.is_some_and(|real| real.starts_with(&folder)))
}

fn copy_file(from: &Path, to: &Path, overwrite: bool) -> Result<(), Error> {
    if overwrite {
        // Opening a file to replace it empties it, so one is never copied over itself.
        let same = |a: Metadata, b: Metadata| (a.dev(), a.ino()) == (b.dev(), b.ino());
        if fs::metadata(from).ok().zip(fs::metadata(to).ok()).is_some_and(|(a, b)| same(a, b)) {
            return Ok(());
        }
        return fs::copy(from, to).map(drop).map_err(Error::of("copy_file_range", from));
    }
    let mut source = File::open(from).map_err(Error::of("openat", from))?;
    let info = source.metadata().map_err(Error::of("fstat", from))?;
    let mode = info.permissions().mode();
    let opened = OpenOptions::new().write(true).create_new(true).mode(mode).open(to);
    let mut target = opened.map_err(Error::of("openat", to))?;
    io::copy(&mut source, &mut target).map_err(Error::of("copy_file_range", from))?;
    // The mask of the process took bits from the permissions of the new file.
    target.set_permissions(Permissions::from_mode(mode)).map_err(Error::of("fchmod", to))
}

fn copy_folder(from: &Path, to: &Path, overwrite: bool) -> Result<(), Error> {
    let mut waiting = vec![(from.to_path_buf(), to.to_path_buf())];
    // The permissions go last, since those of a folder may not let its files in.
    let mut folders = Vec::new();
    while let Some((from, to)) = waiting.pop() {
        make_folder(&to, true, None)?;
        let info = fs::metadata(&from).map_err(Error::of("stat", &from))?;
        for entry in fs::read_dir(&from).map_err(Error::of("openat", &from))? {
            let entry = entry.map_err(Error::of("readdir", &from))?;
            let (source, target) = (entry.path(), to.join(entry.file_name()));
            let kind = entry.file_type().map_err(Error::of("lstat", &source))?;
            if kind.is_dir() {
                waiting.push((source, target));
            } else if kind.is_symlink() {
                copy_link(&source, &target, overwrite)?;
            } else {
                copy_file(&source, &target, overwrite)?;
            }
        }
        folders.push((to, info.permissions()));
    }
    for (folder, permissions) in folders.into_iter().rev() {
        fs::set_permissions(&folder, permissions).map_err(Error::of("chmod", &folder))?;
    }
    Ok(())
}

fn copy_link(from: &Path, to: &Path, overwrite: bool) -> Result<(), Error> {
    let named = fs::read_link(from).map_err(Error::of("readlink", from))?;
    if overwrite && fs::symlink_metadata(to).is_ok_and(|info| !info.is_dir()) {
        fs::remove_file(to).map_err(Error::of("unlink", to))?;
    }
    std::os::unix::fs::symlink(named, to).map_err(Error::of("symlink", to))
}

/// Makes a link at `path` that names `target`, which may not be there.
///
/// # Errors
///
/// The error of the system.
pub fn make_link(target: &Path, path: &Path) -> Result<(), Error> {
    check(target)?;
    check(path)?;
    std::os::unix::fs::symlink(target, path).map_err(Error::of("symlink", path))
}

/// What a link names.
///
/// # Errors
///
/// The error of the system, `EINVAL` for a path that is not a link.
pub fn read_link(path: &Path) -> Result<PathBuf, Error> {
    check(path)?;
    fs::read_link(path).map_err(Error::of("readlink", path))
}

/// The absolute path without links, `.` or `..`.
///
/// # Errors
///
/// The error of the system.
pub fn real_path(path: &Path) -> Result<PathBuf, Error> {
    check(path)?;
    let real = fs::canonicalize(path).map_err(Error::of("realpath", path))?;
    debug_assert!(real.components().all(|part| matches!(part, Component::RootDir | Component::Normal(_))));
    Ok(real)
}

/// Changes the permissions.
///
/// # Errors
///
/// The error of the system.
pub fn set_mode(path: &Path, mode: u32) -> Result<(), Error> {
    check(path)?;
    fs::set_permissions(path, Permissions::from_mode(mode)).map_err(Error::of("chmod", path))
}

/// Changes the owner and the group. Nothing leaves the one that there is.
///
/// # Errors
///
/// The error of the system.
pub fn set_owner(path: &Path, user: Option<u32>, group: Option<u32>) -> Result<(), Error> {
    check(path)?;
    std::os::unix::fs::chown(path, user, group).map_err(Error::of("chown", path))
}

/// Changes the times of the last read and of the last change of the content.
///
/// # Errors
///
/// `EINVAL` for a time that the system cannot keep, or the error of the system.
pub fn set_times(path: &Path, accessed: Nanoseconds, modified: Nanoseconds) -> Result<(), Error> {
    check(path)?;
    let times = system_time(accessed).zip(system_time(modified));
    let (accessed, modified) = times.ok_or_else(|| refused(EINVAL, "utimensat", path))?;
    let file = File::open(path).map_err(Error::of("openat", path))?;
    let times = FileTimes::new().set_accessed(accessed).set_modified(modified);
    file.set_times(times).map_err(Error::of("utimensat", path))
}
