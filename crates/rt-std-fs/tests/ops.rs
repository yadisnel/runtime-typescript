//! The operations on paths and whole files, on the disk.

mod folder;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use folder::Folder;
use rt_std_fs::ops::{self, CopyOptions, Entry, Kind, RemoveOptions, Walk, WriteOptions};
use rt_std_fs::{Error, temp::Temporaries};

const ATOMIC: WriteOptions = WriteOptions { mode: None, append: false, atomic: true, sync: false };
const APPEND: WriteOptions = WriteOptions { mode: None, append: true, atomic: false, sync: false };
const ALL: RemoveOptions = RemoveOptions { recursive: true, force: false };
const TREE: CopyOptions = CopyOptions { recursive: true, overwrite: false };
const REPLACE: CopyOptions = CopyOptions { recursive: true, overwrite: true };

/// The error of an attempt to remove `path`.
fn unsafe_remove(path: impl AsRef<Path>) -> Error {
    Error::UnsafeRemove(path.as_ref().to_string_lossy().into_owned())
}

/// The code of a failure, with the system call for an error of the system.
fn failure<T: std::fmt::Debug>(result: Result<T, Error>) -> (&'static str, &'static str) {
    let error = result.expect_err("a failure");
    let syscall = if let Error::System(e) = &error { e.syscall } else { "" };
    (error.code(), syscall)
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("a file").permissions().mode() & 0o7777
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        all(&mut Walk::new(folder, false).expect("a folder")).into_iter().map(|e| e.name).collect();
    names.sort();
    names
}

fn all(walk: &mut Walk) -> Vec<Entry> {
    let mut entries = Vec::new();
    loop {
        let batch = walk.next_batch(3).expect("entries");
        assert!(batch.len() <= 3);
        if batch.is_empty() {
            return entries;
        }
        entries.extend(batch);
    }
}

#[test]
fn a_file_is_written_and_read() {
    let folder = Folder::new("write");
    let path = folder.at("a");
    for sync in [false, true] {
        ops::write(&path, b"one", WriteOptions { sync, ..WriteOptions::default() }).expect("written");
        assert_eq!(ops::read(&path).as_deref(), Ok(&b"one"[..]));
    }
    ops::write(&path, b" two", APPEND).expect("written");
    ops::write(&path, b" three", WriteOptions { append: true, ..ATOMIC }).expect("written");
    assert_eq!(ops::read(&path).as_deref(), Ok(&b"one two three"[..]));
    ops::write(&path, b"x", WriteOptions::default()).expect("written");
    assert_eq!(ops::read(&path).as_deref(), Ok(&b"x"[..]), "the old content is gone");
    ops::write(&folder.at("new"), b"y", WriteOptions { append: true, ..ATOMIC }).expect("a file that was not there");
    let secret = WriteOptions { mode: Some(0o600), ..WriteOptions::default() };
    ops::write(&folder.at("secret"), b"s", secret).expect("written");
    assert_eq!(mode(&folder.at("secret")), 0o600);
}

#[test]
fn reading_and_writing_fail_with_the_error_of_the_system() {
    let folder = Folder::new("write-fail");
    assert_eq!(failure(ops::read(&folder.at("none"))), ("ENOENT", "openat"));
    assert_eq!(failure(ops::read(&folder.0)), ("EISDIR", "read"));
    for how in [WriteOptions::default(), APPEND, ATOMIC] {
        assert_eq!(failure(ops::write(&folder.at("none/a"), b"", how)), ("ENOENT", "openat"));
    }
    assert_eq!(failure(ops::write(&folder.0, b"", WriteOptions::default())), ("EISDIR", "openat"));
    assert_eq!(failure(ops::write(&folder.0, b"", WriteOptions { append: true, ..ATOMIC })), ("EISDIR", "read"));
    fs::create_dir(folder.at("d")).expect("a folder");
    assert_eq!(failure(ops::write(&folder.at("d"), b"", ATOMIC)), ("EISDIR", "rename"));
    assert_eq!(names(&folder.0), ["d"], "the temporary file is gone");
}

#[test]
fn an_atomic_write_replaces_the_file_and_keeps_its_mode() {
    let folder = Folder::new("atomic");
    let path = folder.at("a");
    ops::write(&path, b"one", ATOMIC).expect("written");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("the mode");
    symlink("a", folder.at("link")).expect("a link");
    let before = ops::stat(&path).expect("a file").inode;
    ops::write(&folder.at("link"), b"two", ATOMIC).expect("written");
    let after = ops::stat(&path).expect("a file");
    assert_eq!((after.mode, after.inode != before), (0o640, true));
    assert_eq!(ops::read(&path).as_deref(), Ok(&b"two"[..]));
    assert_eq!(ops::lstat(&folder.at("link")).expect("a link").kind, Kind::Link, "the link stays");
    ops::write(&path, b"three", WriteOptions { mode: Some(0o604), ..ATOMIC }).expect("written");
    assert_eq!(mode(&path), 0o604);
    assert_eq!(names(&folder.0), ["a", "link"]);
}

#[test]
fn a_reader_never_sees_half_of_an_atomic_write() {
    const SIZE: usize = 200_000;
    let folder = Folder::new("atomic-reader");
    let path = folder.at("a");
    ops::write(&path, &vec![0; SIZE], ATOMIC).expect("written");
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for byte in 1..60 {
                ops::write(&path, &vec![byte; SIZE], ATOMIC).expect("written");
            }
        });
        while !writer.is_finished() {
            let data = ops::read(&path).expect("a file");
            assert!(data.len() == SIZE && data.iter().all(|byte| *byte == data[0]));
        }
    });
}

#[test]
fn what_the_system_knows_of_a_file() {
    let folder = Folder::new("stat");
    fs::write(folder.at("a"), "12345").expect("a file");
    symlink("a", folder.at("link")).expect("a link");
    symlink("none", folder.at("broken")).expect("a link");
    fs::hard_link(folder.at("a"), folder.at("b")).expect("another name");
    let _socket = UnixListener::bind(folder.at("s")).expect("a socket");
    let info = ops::stat(&folder.at("link")).expect("the file");
    assert_eq!((info.size, info.kind, info.links), (5, Kind::File, 2));
    assert_eq!(info, ops::lstat(&folder.at("b")).expect("the file"));
    assert_eq!(ops::lstat(&folder.at("link")).expect("the link").kind, Kind::Link);
    assert_eq!(ops::stat(&folder.0).expect("the folder").kind, Kind::Folder);
    assert_eq!(ops::stat(&folder.at("s")).expect("the socket").kind, Kind::Other);
    assert_eq!(ops::exists(&folder.at("a")), Ok(true));
    assert_eq!(ops::exists(&folder.at("broken")), Ok(false));
    assert_eq!(failure(ops::exists(&folder.at("a/b"))), ("ENOTDIR", "stat"));
    assert_eq!(failure(ops::stat(&folder.at("broken"))), ("ENOENT", "stat"));
    assert_eq!(failure(ops::lstat(&folder.at("none"))), ("ENOENT", "lstat"));
}

#[test]
fn times_mode_and_owner_change() {
    let folder = Folder::new("change");
    let path = folder.at("a");
    fs::write(&path, "").expect("a file");
    for (accessed, modified) in [(1_500_000_000_000_001_000, 1_600_000_000_999_999_000), (0, -1_500_000_000)] {
        ops::set_times(&path, accessed, modified).expect("the times");
        let info = ops::stat(&path).expect("a file");
        assert_eq!((info.accessed, info.modified), (accessed, modified));
        assert!(info.changed > 1_600_000_000_000_000_000);
    }
    assert_eq!(failure(ops::set_times(&path, i128::MAX, 0)), ("EINVAL", "utimensat"));
    assert_eq!(failure(ops::set_times(&folder.at("none"), 0, 0)), ("ENOENT", "utimensat"));
    ops::set_mode(&path, 0o751).expect("the mode");
    let info = ops::stat(&path).expect("a file");
    assert_eq!(info.mode, 0o751);
    ops::set_owner(&path, Some(info.user), None).expect("its own user");
    assert_eq!(failure(ops::set_mode(&folder.at("none"), 0)), ("ENOENT", "chmod"));
    assert_eq!(failure(ops::set_owner(&folder.at("none"), None, None)), ("ENOENT", "chown"));
}

#[test]
fn a_folder_is_read_in_batches() {
    let folder = Folder::new("walk");
    fs::create_dir_all(folder.at("d/e")).expect("folders");
    for name in ["1", "2", "3", "4", "d/5", "d/e/6"] {
        fs::write(folder.at(name), "").expect("a file");
    }
    symlink("..", folder.at("d/up")).expect("a link");
    assert_eq!(names(&folder.0), ["1", "2", "3", "4", "d"]);
    let mut found = all(&mut Walk::new(&folder.0, true).expect("a folder"));
    found.sort_by(|a, b| a.path.cmp(&b.path));
    let paths: Vec<PathBuf> =
        ["1", "2", "3", "4", "d", "d/5", "d/e", "d/e/6", "d/up"].map(|path| folder.at(path)).into();
    assert_eq!(found.iter().map(|entry| entry.path.clone()).collect::<Vec<_>>(), paths);
    let kinds: Vec<Kind> = found.iter().map(|entry| entry.kind).collect();
    assert_eq!(kinds[4..], [Kind::Folder, Kind::File, Kind::Folder, Kind::File, Kind::Link]);
    assert_eq!(found[7].name, "6");
    assert_eq!(failure(Walk::new(&folder.at("none"), false)), ("ENOENT", "openat"));
    // A folder that disappears before its turn.
    let mut walk = Walk::new(&folder.0, true).expect("a folder");
    assert_eq!(walk.next_batch(5).expect("entries").len(), 5);
    fs::remove_dir_all(folder.at("d")).expect("removed");
    assert_eq!(walk.next_batch(5), Ok(vec![]));
}

#[test]
fn folders_are_made() {
    let folder = Folder::new("mkdir");
    ops::make_folder(&folder.at("a"), false, Some(0o700)).expect("made");
    assert_eq!(mode(&folder.at("a")), 0o700);
    assert_eq!(failure(ops::make_folder(&folder.at("a"), false, None)), ("EEXIST", "mkdir"));
    assert_eq!(failure(ops::make_folder(&folder.at("x/y"), false, None)), ("ENOENT", "mkdir"));
    for _ in 0..2 {
        ops::make_folder(&folder.at("x/y"), true, None).expect("made, or already there");
    }
}

#[test]
fn files_links_and_folders_are_removed() {
    let folder = Folder::new("remove");
    fs::create_dir_all(folder.at("d/e")).expect("folders");
    fs::write(folder.at("a"), "").expect("a file");
    symlink("d", folder.at("link")).expect("a link");
    ops::remove(&folder.at("a"), RemoveOptions::default(), None).expect("removed");
    ops::remove(&folder.at("link"), ALL, None).expect("removed");
    assert_eq!(names(&folder.0), ["d"], "what the link names stays");
    assert_eq!(failure(ops::remove(&folder.at("d"), RemoveOptions::default(), None)), ("ENOTEMPTY", "rmdir"));
    ops::remove(&folder.at("d/e"), RemoveOptions::default(), None).expect("an empty folder");
    ops::remove(&folder.at("d"), ALL, None).expect("removed");
    assert_eq!(failure(ops::remove(&folder.at("d"), ALL, None)), ("ENOENT", "lstat"));
    ops::remove(&folder.at("d"), RemoveOptions { recursive: false, force: true }, None).expect("not there");
}

/// Only [`RemoveOptions::default`] is used on the root, which would refuse a folder with content by itself.
#[test]
fn the_root_and_the_project_are_not_removed() {
    let folder = Folder::new("unsafe");
    fs::create_dir_all(folder.at("project/src")).expect("folders");
    symlink("project", folder.at("link")).expect("a link");
    let project = folder.at("project");
    for path in [Path::new("/"), Path::new("/usr/../")] {
        assert_eq!(ops::remove(path, RemoveOptions::default(), None), Err(unsafe_remove(path)), "{path:?}");
    }
    for path in [project.clone(), folder.at("project/src/.."), folder.0.clone(), folder.at("link/.")] {
        assert_eq!(ops::remove(&path, RemoveOptions::default(), Some(&project)), Err(unsafe_remove(&path)), "{path:?}");
    }
    ops::remove(&folder.at("link"), ALL, Some(&project)).expect("only the link");
    ops::remove(&folder.at("project/src"), ALL, Some(&project)).expect("a folder of the project");
    ops::remove(&project, ALL, Some(&folder.at("none"))).expect("another project");
}

#[test]
fn a_file_is_renamed() {
    let folder = Folder::new("rename");
    fs::write(folder.at("a"), "1").expect("a file");
    ops::rename(&folder.at("a"), &folder.at("b")).expect("renamed");
    assert_eq!(names(&folder.0), ["b"]);
    assert_eq!(failure(ops::rename(&folder.at("a"), &folder.at("b"))), ("ENOENT", "rename"));
}

#[test]
fn a_file_is_copied_with_its_mode() {
    let folder = Folder::new("copy");
    let (a, b) = (folder.at("a"), folder.at("b"));
    fs::write(&a, "new").expect("a file");
    fs::set_permissions(&a, fs::Permissions::from_mode(0o757)).expect("the mode");
    ops::copy(&a, &b, CopyOptions::default()).expect("copied");
    assert_eq!((ops::read(&b).as_deref(), mode(&b)), (Ok(&b"new"[..]), 0o757));
    fs::write(&b, "older").expect("a file");
    assert_eq!(failure(ops::copy(&a, &b, CopyOptions::default())), ("EEXIST", "openat"));
    ops::copy(&a, &b, REPLACE).expect("copied");
    assert_eq!(ops::read(&b).as_deref(), Ok(&b"new"[..]));
    symlink("a", folder.at("link")).expect("a link");
    for same in [&a, &folder.at("link")] {
        ops::copy(&a, same, REPLACE).expect("nothing to do");
        assert_eq!(ops::read(&a).as_deref(), Ok(&b"new"[..]), "a file over itself keeps its content");
    }
    assert_eq!(failure(ops::copy(&folder.at("none"), &b, REPLACE)), ("ENOENT", "stat"));
    assert_eq!(failure(ops::copy(&folder.0, &b, CopyOptions::default())), ("EISDIR", "copy_file_range"));
}

#[test]
fn a_folder_is_copied_with_all_it_has() {
    let folder = Folder::new("copy-tree");
    fs::create_dir_all(folder.at("a/d/e")).expect("folders");
    fs::write(folder.at("a/d/1"), "1").expect("a file");
    symlink("d/1", folder.at("a/link")).expect("a link");
    // A folder that its owner does not write in is copied with what it has.
    fs::set_permissions(folder.at("a/d"), fs::Permissions::from_mode(0o555)).expect("the mode");
    let writable = || {
        for path in ["a/d", "b/d"].map(|path| folder.at(path)) {
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("the mode");
        }
    };
    ops::copy(&folder.at("a"), &folder.at("b"), TREE).expect("copied");
    assert_eq!(
        (names(&folder.at("b")), names(&folder.at("b/d"))),
        (names(&folder.at("a")), vec!["1".into(), "e".into()])
    );
    assert_eq!(mode(&folder.at("b/d")), 0o555);
    assert_eq!(ops::read_link(&folder.at("b/link")), Ok("d/1".into()));
    writable();
    assert!(["EEXIST"].contains(&failure(ops::copy(&folder.at("a"), &folder.at("b"), TREE)).0));
    ops::copy(&folder.at("a"), &folder.at("b"), REPLACE).expect("over the first copy");
    for inside in ["a", "a/new/copy", "a/d/../d/e/f"] {
        assert_eq!(failure(ops::copy(&folder.at("a"), &folder.at(inside), REPLACE)).0, "EINVAL", "{inside}");
    }
}

#[test]
fn links_and_real_paths() {
    let folder = Folder::new("links");
    fs::write(folder.at("a"), "").expect("a file");
    ops::make_link(Path::new("a"), &folder.at("link")).expect("made");
    assert_eq!(ops::read_link(&folder.at("link")), Ok("a".into()));
    assert_eq!(ops::real_path(&folder.at("./link")), Ok(folder.at("a")));
    assert_eq!(failure(ops::make_link(Path::new("a"), &folder.at("link"))), ("EEXIST", "symlink"));
    assert_eq!(failure(ops::read_link(&folder.at("a"))), ("EINVAL", "readlink"));
    assert_eq!(failure(ops::real_path(&folder.at("none"))), ("ENOENT", "realpath"));
}

#[test]
fn a_path_without_bytes_or_with_a_nul_is_refused() {
    let good = Path::new("a");
    for bad in ["", "a\0b"].map(Path::new) {
        let results = [
            ops::read(bad).map(drop),
            ops::write(bad, b"", WriteOptions::default()),
            ops::exists(bad).map(drop),
            ops::stat(bad).map(drop),
            ops::lstat(bad).map(drop),
            Walk::new(bad, false).map(drop),
            ops::make_folder(bad, true, None),
            ops::remove(bad, ALL, None),
            ops::rename(bad, good),
            ops::rename(good, bad),
            ops::copy(bad, good, TREE),
            ops::copy(good, bad, TREE),
            ops::make_link(bad, good),
            ops::make_link(good, bad),
            ops::read_link(bad).map(drop),
            ops::real_path(bad).map(drop),
            ops::set_mode(bad, 0),
            ops::set_owner(bad, None, None),
            ops::set_times(bad, 0, 0),
            Temporaries::default().folder(bad, "").map(drop),
        ];
        assert!(results.iter().all(|result| *result == Err(Error::InvalidPath)), "{results:?}");
    }
}
