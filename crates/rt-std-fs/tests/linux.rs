//! The futures of `disk` and `watching` on each backend of the engine. One engine per process: each case runs this
//! program again with `RT_FS_CASE` naming it (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

#[path = "folder/mod.rs"]
mod folder;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use folder::Folder;
use rt_runtime::{Backend, CoreId, Runtime};
use rt_std_fs::Error;
use rt_std_fs::disk::{self, blocking};
use rt_std_fs::ops::{self, WriteOptions};
use rt_std_fs::watch::{Event, Kind};
use rt_std_fs::watching::Watching;

const CASE_VAR: &str = "RT_FS_CASE";
const CASES: [&str; 6] = ["contents", "errors", "pipe", "file", "tree", "flood"];
const BLOCK: usize = 128 * 1024;
const PLAIN: WriteOptions = WriteOptions { mode: None, append: false, atomic: false, sync: false };

/// Bytes that show a block out of its place.
fn bytes(len: usize) -> Vec<u8> {
    (0..len).map(|at| u8::try_from((at / 7 + at / BLOCK) % 251).expect("a byte")).collect()
}

/// Files of the sizes around a block, written in every way, as the blocking functions see them.
async fn check_contents(folder: &Folder) {
    let path = folder.at("a");
    for size in [0, 1, 4095, 4097, BLOCK - 1, BLOCK, BLOCK + 1, 3 * BLOCK + 5, 20 * BLOCK] {
        let data = bytes(size);
        for how in [PLAIN, WriteOptions { sync: true, ..PLAIN }, WriteOptions { atomic: true, ..PLAIN }] {
            disk::write(path.clone(), data.clone(), how).await.expect("written");
            assert_eq!(ops::read(&path).expect("a file"), data, "{size} bytes with {how:?}");
            assert_eq!(disk::read(path.clone()).await.expect("a file"), data, "{size} bytes read");
        }
        for atomic in [false, true] {
            ops::write(&path, b"start", PLAIN).expect("written");
            let how = WriteOptions { append: true, atomic, ..PLAIN };
            disk::write(path.clone(), data.clone(), how).await.expect("written");
            let all = ops::read(&path).expect("a file");
            assert_eq!((&all[..5], &all[5..]), (&b"start"[..], &data[..]), "{size} bytes added, atomic {atomic}");
        }
    }
    assert_eq!(fs::read_dir(&folder.0).expect("the folder").count(), 1, "no temporary file stays");
    // A file of the system says that it has no bytes.
    let status = disk::read("/proc/self/status".into()).await.expect("a file");
    assert!(status.starts_with(b"Name:"));
}

async fn check_errors(folder: &Folder) {
    let code = |result: Result<(), Error>| result.expect_err("a failure").code();
    assert_eq!(code(disk::read(folder.at("none")).await.map(drop)), "ENOENT");
    assert_eq!(code(disk::read(folder.0.clone()).await.map(drop)), "EISDIR");
    assert_eq!(code(disk::read(PathBuf::new()).await.map(drop)), "ERR_INVALID_PATH");
    assert_eq!(code(disk::write(folder.at("none/a"), vec![1], PLAIN).await), "ENOENT");
    fs::create_dir(folder.at("d")).expect("a folder");
    assert_eq!(code(disk::write(folder.at("d"), vec![1], WriteOptions { atomic: true, ..PLAIN }).await), "EISDIR");
    assert_eq!(code(disk::write("/dev/full".into(), vec![1], PLAIN).await), "ENOSPC");
    assert_eq!(fs::read_dir(&folder.0).expect("the folder").count(), 1, "no temporary file stays");
    let failed = blocking(Path::new("a"), || -> Result<(), Error> { panic!("a panic of the call") }).await;
    assert_eq!(code(failed), "EIO");
    let missing = Watching::start(folder.at("none"), true).await.map(drop);
    assert_eq!(code(missing), "ENOENT");
}

/// A pipe has no offsets, and is opened once.
async fn check_pipe(folder: &Folder) {
    let path = folder.at("p");
    assert!(Command::new("mkfifo").arg(&path).status().expect("mkfifo").success());
    let writer = path.clone();
    let writer = std::thread::spawn(move || fs::write(writer, bytes(300_000)));
    assert_eq!(disk::read(path.clone()).await.expect("the bytes"), bytes(300_000));
    writer.join().expect("the writer").expect("written");
    let reader = path.clone();
    let reader = std::thread::spawn(move || fs::read(reader));
    disk::write(path, bytes(300_000), PLAIN).await.expect("written");
    assert_eq!(reader.join().expect("the reader").expect("read"), bytes(300_000));
}

async fn next(watching: &mut Watching) -> Event {
    watching.next().await.expect("an event").expect("no failure")
}

fn event(kind: Kind, path: PathBuf) -> Event {
    Event { kind, path, from: None }
}

async fn check_file(folder: &Folder) {
    let path = folder.at("a");
    fs::write(&path, "1").expect("a file");
    let mut watching = Watching::start(path.clone(), false).await.expect("a watch");
    fs::write(folder.at("other"), "1").expect("a file");
    ops::write(&path, b"2", WriteOptions { atomic: true, ..PLAIN }).expect("written");
    assert_eq!(next(&mut watching).await, event(Kind::Modify, path.clone()));
    fs::remove_file(&path).expect("removed");
    assert_eq!(next(&mut watching).await, event(Kind::Remove, path.clone()));
    fs::rename(folder.at("other"), &path).expect("renamed");
    assert_eq!(next(&mut watching).await, event(Kind::Create, path.clone()));
    // Out of the folder: the other half of the move does not come.
    let other = Folder::new("file-out");
    fs::rename(&path, other.at("a")).expect("renamed");
    assert_eq!(next(&mut watching).await, event(Kind::Remove, path));
}

async fn check_tree(folder: &Folder) {
    let root = folder.at("w");
    fs::create_dir_all(root.join("old/deep")).expect("folders");
    let mut watching = Watching::start(root.clone(), true).await.expect("a watch");
    fs::write(root.join("old/deep/x"), "").expect("a file");
    assert_eq!(next(&mut watching).await, event(Kind::Create, root.join("old/deep/x")));
    fs::rename(root.join("old"), root.join("new")).expect("renamed");
    let renamed = Event { kind: Kind::Rename, path: root.join("new"), from: Some(root.join("old")) };
    assert_eq!(next(&mut watching).await, renamed);
    fs::remove_file(root.join("new/deep/x")).expect("removed");
    assert_eq!(next(&mut watching).await, event(Kind::Remove, root.join("new/deep/x")));
    // A whole tree at once: each path comes one time, whether its event or the list of its folder gave it.
    fs::create_dir_all(root.join("a/b/c")).expect("folders");
    fs::write(root.join("a/b/c/y"), "").expect("a file");
    let mut seen = BTreeSet::new();
    for _ in 0..4 {
        let event = next(&mut watching).await;
        assert!(event.kind == Kind::Create && seen.insert(event.path.clone()), "{event:?}");
    }
    assert_eq!(seen, ["a", "a/b", "a/b/c", "a/b/c/y"].map(|path| root.join(path)).into());
    fs::remove_dir_all(&root).expect("removed");
    let mut last = None;
    while let Some(event) = watching.next().await {
        last = Some(event.expect("no failure"));
    }
    assert_eq!(last, Some(event(Kind::Remove, root)));
}

/// More events than the kernel keeps, 16,384 unless the machine says otherwise.
async fn check_flood(folder: &Folder) {
    let limit = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").expect("the limit");
    let limit: usize = limit.trim().parse().expect("a number");
    let mut watching = Watching::start(folder.0.clone(), true).await.expect("a watch");
    // The core does not read while it works here. Two files, because the kernel joins equal events.
    for at in 0..=limit {
        fs::write(folder.at(if at % 2 == 0 { "a" } else { "b" }), "1").expect("written");
    }
    while next(&mut watching).await.kind != Kind::Overflow {}
    fs::create_dir(folder.at("after")).expect("a folder");
    while next(&mut watching).await != event(Kind::Create, folder.at("after")) {}
}

async fn check(case: &str) {
    let folder = Folder::new(case);
    match case {
        "contents" => check_contents(&folder).await,
        "errors" => check_errors(&folder).await,
        "pipe" => check_pipe(&folder).await,
        "file" => check_file(&folder).await,
        "tree" => check_tree(&folder).await,
        "flood" => check_flood(&folder).await,
        _ => panic!("no case {case}"),
    }
}

fn run_case(case: String, backend: Backend) -> i32 {
    let runtime =
        Runtime::builder().cores(1).memory_per_core(256 << 20).reactor_backend(backend).build().expect("build");
    runtime.run(move |_: CoreId| {
        let case = case.clone();
        async move {
            check(&case).await;
            0
        }
    })
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let mut failures = Vec::new();
    for backend in Backend::ALL {
        for case in CASES {
            let name = format!("{case} {}", backend.name());
            let output = Command::new(&exe).env(CASE_VAR, &name).output().expect("the case runs");
            if !output.status.success() {
                failures.push(format!("{name}: {}, {}", output.status, String::from_utf8_lossy(&output.stderr)));
            }
        }
    }
    if failures.is_empty() {
        0
    } else {
        eprintln!("failed: {failures:#?}");
        1
    }
}

pub(crate) fn main() {
    let code = match std::env::var(CASE_VAR) {
        Ok(name) => {
            let (case, backend) = name.split_once(' ').expect("a case and a backend");
            let backend = Backend::ALL.into_iter().find(|b| b.name() == backend).expect("a backend");
            run_case(case.to_owned(), backend)
        }
        Err(_) => run_all(),
    };
    std::process::exit(code);
}
