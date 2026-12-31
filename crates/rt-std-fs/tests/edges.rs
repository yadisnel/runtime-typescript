//! The operations on what is not a plain file or a plain path: pipes, files that nobody reads, links to nothing.

#[path = "folder/mod.rs"]
mod folder;

use std::fs;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Duration;

use folder::Folder;
use rt_std_fs::Error;
use rt_std_fs::ops::{self, CopyOptions, RemoveOptions, WriteOptions};

/// Far more than any of these operations takes.
const LONG: Duration = Duration::from_secs(10);
const ALL: RemoveOptions = RemoveOptions { recursive: true, force: true };
const ATOMIC: WriteOptions = WriteOptions { mode: None, append: false, atomic: true, sync: false };

fn system(error: &Error) -> (&'static str, &'static str, &str) {
    let Error::System(system) = error else { panic!("{error:?}") };
    (error.code(), system.syscall, &system.path)
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("a file").permissions().mode() & 0o7777
}

fn pipe(path: &Path) {
    assert!(Command::new("mkfifo").arg(path).status().expect("mkfifo").success());
}

/// What `call` gives, which may not wait for the other end of a pipe.
fn soon<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static) -> T {
    let (says, given) = channel();
    std::thread::spawn(move || says.send(call()));
    given.recv_timeout(LONG).expect("the call does not wait")
}

#[test]
fn a_copy_does_not_wait_for_a_pipe() {
    for overwrite in [false, true] {
        let folder = Folder::new(if overwrite { "copy-pipe-over" } else { "copy-pipe" });
        fs::create_dir(folder.at("d")).expect("a folder");
        pipe(&folder.at("d/p"));
        for (from, recursive) in [("d/p", false), ("d", true)] {
            let (from, to) = (folder.at(from), folder.at("copy"));
            let error = soon(move || ops::copy(&from, &to, CopyOptions { recursive, overwrite })).expect_err("a pipe");
            let pipe = folder.at("d/p");
            assert_eq!(system(&error), ("EINVAL", "copy_file_range", &*pipe.to_string_lossy()));
        }
    }
}

#[test]
fn a_copy_that_cannot_be_written_names_its_path() {
    let folder = Folder::new("copy-path");
    fs::write(folder.at("a"), "1").expect("a file");
    let to = folder.at("none/b");
    for overwrite in [false, true] {
        let how = CopyOptions { recursive: false, overwrite };
        let error = ops::copy(&folder.at("a"), &to, how).expect_err("no folder");
        assert_eq!(system(&error), ("ENOENT", "openat", &*to.to_string_lossy()), "overwrite {overwrite}");
    }
}

#[test]
fn a_copy_over_a_file_leaves_nothing_of_it() {
    let folder = Folder::new("copy-over");
    fs::write(folder.at("a"), "new").expect("a file");
    fs::set_permissions(folder.at("a"), fs::Permissions::from_mode(0o640)).expect("the mode");
    fs::write(folder.at("b"), "what there was before").expect("a file");
    let how = CopyOptions { recursive: false, overwrite: true };
    ops::copy(&folder.at("a"), &folder.at("b"), how).expect("copied");
    assert_eq!((fs::read(folder.at("b")).expect("a file"), mode(&folder.at("b"))), (b"new".to_vec(), 0o640));
}

#[test]
fn a_link_with_a_slash_at_its_end_is_still_a_link() {
    let folder = Folder::new("remove-slash");
    for end in ["/", "//"] {
        fs::create_dir_all(folder.at("d")).expect("a folder");
        fs::write(folder.at("d/kept"), "1").expect("a file");
        symlink("d", folder.at("link")).expect("a link");
        ops::remove(&folder.at(&format!("link{end}")), ALL, None).expect("removed");
        assert_eq!(fs::read(folder.at("d/kept")).expect("what the link names stays"), b"1");
        assert!(fs::symlink_metadata(folder.at("link")).is_err(), "the link is gone");
    }
    ops::remove(&folder.at("d/"), ALL, None).expect("a folder with its slash");
    fs::write(folder.at("a"), "1").expect("a file");
    let error = ops::remove(&folder.at("a/"), ALL, None).expect_err("a file is no folder");
    assert_eq!(error.code(), "ENOTDIR");
}

#[test]
fn the_times_change_without_opening_the_file() {
    let folder = Folder::new("times");
    let path = folder.at("pipe");
    pipe(&path);
    let name = path.clone();
    soon(move || ops::set_times(&name, 1_500_000_000, -500_000_000)).expect("the times");
    let info = ops::stat(&path).expect("a file");
    assert_eq!((info.accessed, info.modified), (1_500_000_000, -500_000_000));
}

#[test]
fn an_atomic_write_through_a_link_to_nothing_makes_what_it_names() {
    let folder = Folder::new("atomic-link");
    fs::create_dir(folder.at("d")).expect("a folder");
    symlink("d/next", folder.at("first")).expect("a link");
    symlink("../made", folder.at("d/next")).expect("a link");
    ops::write(&folder.at("first"), b"1", ATOMIC).expect("written");
    assert_eq!(fs::read(folder.at("made")).expect("a file"), b"1");
    assert!(fs::symlink_metadata(folder.at("first")).expect("a link").is_symlink());
    symlink("circle", folder.at("circle")).expect("a link");
    assert_eq!(ops::write(&folder.at("circle"), b"1", ATOMIC).expect_err("a circle").code(), "ELOOP");
}

#[test]
fn the_mask_of_the_process_counts_for_an_atomic_write() {
    let folder = Folder::new("atomic-mask");
    fs::OpenOptions::new().write(true).create_new(true).mode(0o777).open(folder.at("plain")).expect("a file");
    ops::write(&folder.at("atomic"), b"1", WriteOptions { mode: Some(0o777), ..ATOMIC }).expect("written");
    assert_eq!(mode(&folder.at("atomic")), mode(&folder.at("plain")));
}

/// The old content is of its owner alone, also while it is copied.
#[test]
fn an_atomic_addition_never_shows_what_a_private_file_has() {
    const SIZE: u64 = 256 << 20;
    let folder = Folder::new("atomic-private");
    let path = folder.at("private");
    let file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).expect("a file");
    file.set_len(SIZE).expect("the size");
    let name = path.clone();
    let writer = std::thread::spawn(move || ops::write(&name, b"1", WriteOptions { append: true, ..ATOMIC }));
    let mut seen = Vec::new();
    while !writer.is_finished() {
        for entry in fs::read_dir(&folder.0).expect("the folder").flatten() {
            // The temporary file may go away here.
            seen.extend(entry.metadata().map(|info| info.mode() & 0o7777));
        }
    }
    writer.join().expect("the writer").expect("written");
    assert!(seen.iter().all(|mode| mode.trailing_zeros() >= 6), "{seen:?}");
    assert_eq!(fs::metadata(&path).expect("a file").size(), SIZE + 1);
}
