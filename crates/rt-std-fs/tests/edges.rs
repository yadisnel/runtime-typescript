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
