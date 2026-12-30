//! What `rt doctor` finds in machines that lack each thing (040 FR-010).

use std::fs;
use std::path::{Path, PathBuf};

use rt_cli::cmd::doctor::{Machine, State, checks};

const NOTHING: fn(&str, &[&str]) -> Option<String> = |_, _| None;

/// A Linux machine with everything, in a folder.
fn machine(name: &str, ask: fn(&str, &[&str]) -> Option<String>) -> Machine {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("doctor-{name}"));
    // What a run that failed left.
    let _ = fs::remove_dir_all(&root);
    for folder in ["rt/std", "rt/sysroot/musl-linux-x64/lib", "rt/sysroot/musl-linux-arm64/lib"] {
        fs::create_dir_all(root.join(folder)).expect("a folder");
    }
    let files = [
        "rt/lib/rt/linux-x64-musl/librt_runtime.a",
        "rt/lib/rt/linux-x64-musl/librt_runtime.bc",
        "rt/lib/rt/linux-x64-musl/librt_profile.a",
        "rt/lib/rt/linux-arm64-musl/librt_runtime.a",
        "rt/lib/rt/linux-arm64-musl/librt_runtime.bc",
        "rt/lib/rt/linux-arm64-musl/librt_profile.a",
        "usr/lib/aarch64-linux-gnu/crt1.o",
        "usr/lib/aarch64-linux-gnu/libc.so",
    ];
    for file in files.map(|file| root.join(file)) {
        fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        fs::write(file, "").expect("a file");
    }
    let reactor = Some((true, "io_uring is available".to_owned()));
    Machine { toolchain: root.join("rt"), root, platform: ("linux", "aarch64"), reactor, ask }
}

/// What is not right, with what fixes it.
fn lacks(machine: &Machine, crates: bool) -> Vec<(State, String, String)> {
    let all = checks(machine, crates).into_iter().filter(|check| check.state != State::Good);
    all.map(|check| (check.state, check.found, check.fix)).collect()
}

fn lack(state: State, found: &str, fix: &str) -> (State, String, String) {
    (state, found.to_owned(), fix.to_owned())
}

#[test]
fn a_whole_machine_lacks_nothing() {
    let machine = machine("whole", NOTHING);
    let found: Vec<String> = checks(&machine, false).into_iter().map(|check| check.found).collect();
    let folder = |path: &str| machine.root.join(path).display().to_string();
    let expected = [
        "this machine is linux-arm64".to_owned(),
        "io_uring is available".to_owned(),
        format!("the toolchain is in `{}`", folder("rt")),
        "the toolchain builds for linux-x64".to_owned(),
        "the toolchain builds for linux-arm64".to_owned(),
        format!("`--libc gnu` links with the glibc of `{}`", folder("usr/lib/aarch64-linux-gnu")),
    ];
    assert_eq!((found, lacks(&machine, false)), (expected.to_vec(), Vec::new()));
}

#[test]
fn another_system_is_an_error() {
    let mut machine = machine("system", NOTHING);
    machine.platform = ("macos", "aarch64");
    machine.reactor = None;
    let found = "this machine is macos on aarch64, and rt runs on Linux on x86_64 and arm64";
    assert_eq!(lacks(&machine, false), [lack(State::Bad, found, "run rt in a Linux machine or container")]);
}

#[test]
fn a_kernel_without_io_uring_is_a_warning() {
    let mut machine = machine("kernel", NOTHING);
    machine.reactor = Some((false, "the kernel is 5.10, older than 5.15".to_owned()));
    let found = "programs use epoll, which is slower: the kernel is 5.10, older than 5.15";
    let fix = "use Linux 5.15 or later; in Docker, allow io_uring in the seccomp profile";
    assert_eq!(lacks(&machine, false), [lack(State::Lacking, found, fix)]);
}

#[test]
fn what_the_toolchain_lacks_is_an_error() {
    let machine = machine("toolchain", NOTHING);
    let at = |path: &str| machine.toolchain.join(path);
    fs::remove_dir(at("std")).expect("removed");
    fs::remove_file(at("lib/rt/linux-x64-musl/librt_runtime.bc")).expect("removed");
    fs::remove_dir(at("sysroot/musl-linux-arm64/lib")).expect("removed");
    let fix = "install rt again with `rt upgrade`";
    let shown = |path: &Path| path.display().to_string();
    let library = format!("the toolchain has no standard library in `{}`", shown(&at("std")));
    let x64 = shown(&at("lib/rt/linux-x64-musl/librt_runtime.bc"));
    let arm64 = shown(&at("sysroot/musl-linux-arm64/lib"));
    let expected = [
        lack(State::Bad, &library, fix),
        lack(State::Bad, &format!("rt cannot build for linux-x64: there is no `{x64}`"), fix),
        lack(State::Bad, &format!("rt cannot build for linux-arm64: there is no `{arm64}`"), fix),
    ];
    assert_eq!(lacks(&machine, false), expected);
}

#[test]
fn glibc_is_looked_for_where_each_distribution_has_it() {
    let machine = machine("glibc", NOTHING);
    fs::rename(machine.root.join("usr/lib/aarch64-linux-gnu"), machine.root.join("usr/lib64")).expect("moved");
    assert_eq!(lacks(&machine, false), []);
    fs::remove_file(machine.root.join("usr/lib64/crt1.o")).expect("removed");
    let found = "there are no glibc files for `rt build --libc gnu`; other builds do not need them";
    let fix = "`apt install libc6-dev`, or `dnf install glibc-devel`";
    assert_eq!(lacks(&machine, false), [lack(State::Lacking, found, fix)]);
}

#[test]
fn a_project_with_crates_needs_rust() {
    let none = lacks(&machine("no-rust", NOTHING), true);
    assert_eq!(none.iter().map(|lack| lack.0).collect::<Vec<_>>(), [State::Bad, State::Lacking]);
    assert_eq!(none[0].2, "install Rust from https://rustup.rs");
    assert_eq!(none[1].2, "install Docker and start it");
    let one = machine("one-target", |program, _| match program {
        "rustc" => Some("rustc 1.98.0".to_owned()),
        "rustup" => Some("aarch64-unknown-linux-musl\nwasm32-unknown-unknown".to_owned()),
        _ => Some("28.0".to_owned()),
    });
    let found = "rustc 1.98.0 cannot build crates for x86_64-unknown-linux-musl";
    let fix = "`rustup target add x86_64-unknown-linux-musl`";
    assert_eq!(lacks(&one, true), [lack(State::Lacking, found, fix)]);
    let distribution = machine("without-rustup", |program, _| (program != "rustup").then(|| "1".to_owned()));
    assert_eq!(lacks(&distribution, true), [], "a Rust of the distribution has no `rustup` to ask");
}
