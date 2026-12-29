//! The executable of `examples/hello` needs nothing else (013 SC-001): no interpreter, no library and no file. It is the
//! same one wherever it is built (013 SC-003).

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, target};
use rt_names::{LINUX_ARM64, LINUX_X64, Target};

/// The machines of an ELF file, in `e_machine`.
const X86_64: u64 = 62;
const AARCH64: u64 = 183;
/// A position-independent executable, in `e_type`.
const ET_DYN: u64 = 3;
/// The types of the segments with the dynamic section and with the name of the interpreter.
const PT_DYNAMIC: u64 = 2;
const PT_INTERP: u64 = 3;
/// The entry of the dynamic section with a library that the executable needs, and the size of an entry.
const DT_NEEDED: u64 = 1;
const DYNAMIC_ENTRY: usize = 16;

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| {
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    toolchain.add(if target() == LINUX_X64 { LINUX_ARM64 } else { LINUX_X64 });
    toolchain
});

fn folder() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("static-binary")
}

fn hello(target: Target) -> PathBuf {
    TOOLCHAIN.example_with("hello", &folder().join(target.name), &["--target", target.name])
}

/// The number of `size` bytes at `at`, whose first byte is the lowest.
fn number(file: &[u8], at: usize, size: usize) -> u64 {
    file[at..at + size].iter().rev().fold(0, |value, byte| value << 8 | u64::from(*byte))
}

fn place(file: &[u8], at: usize) -> usize {
    usize::try_from(number(file, at, 8)).expect("a place of the file")
}

/// The type of each segment, with its bytes of the file.
fn segments(file: &[u8]) -> Vec<(u64, &[u8])> {
    let (first, size, count) = (place(file, 32), number(file, 54, 2), number(file, 56, 2));
    let headers = (0..count).map(|index| first + usize::try_from(index * size).expect("a header of the file"));
    let segment = |at: usize| {
        let begin = place(file, at + 8);
        (number(file, at, 4), &file[begin..begin + place(file, at + 32)])
    };
    headers.map(segment).collect()
}

// covers 013/FR-003, 013/FR-006
#[test]
fn the_executable_of_each_target_needs_no_other_file() {
    for (target, machine) in [(LINUX_X64, X86_64), (LINUX_ARM64, AARCH64)] {
        let file = fs::read(hello(target)).expect("the executable");
        assert_eq!(&file[..4], b"\x7fELF", "{}", target.name);
        assert_eq!((number(&file, 16, 2), number(&file, 18, 2)), (ET_DYN, machine), "{}", target.name);
        let segments = segments(&file);
        assert!(segments.iter().all(|(kind, _)| *kind != PT_INTERP), "{} has an interpreter", target.name);
        let entries = segments.iter().filter(|(kind, _)| *kind == PT_DYNAMIC);
        let mut entries = entries.flat_map(|(_, bytes)| bytes.as_chunks::<DYNAMIC_ENTRY>().0);
        assert!(entries.all(|entry| number(entry, 0, 8) != DT_NEEDED), "{} needs a library", target.name);
    }
}

// covers 013/FR-010, 013/SC-003
#[test]
fn another_place_gives_the_same_bytes() {
    let elsewhere = folder().join("a folder with another name");
    let moved = TOOLCHAIN.copied(&elsewhere.join("installed"));
    let options = ["--target", target().name];
    let built = [
        fs::read(TOOLCHAIN.example_with("hello", &folder().join("here"), &options)).expect("the executable"),
        fs::read(moved.example_with("hello", &elsewhere, &options)).expect("the other executable"),
    ];
    let differs = built[0].iter().zip(&built[1]).position(|(one, other)| one != other);
    assert_eq!((built[0].len(), differs), (built[1].len(), None));
}

// covers 013/SC-001, 054/FR-011
#[test]
fn the_executable_serves_from_an_empty_root() {
    let root = folder().join("root");
    fs::create_dir_all(&root).expect("an empty folder");
    fs::copy(hello(target()), root.join("hello")).expect("the executable alone");
    let mut command = Command::new("/usr/sbin/chroot");
    let server = Server::run(command.arg(&root).arg("/hello"), &[("RT_CORES", "1")]);
    assert_eq!(Client::connect(server.address).get("/").body, "Hello, world!");
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
}
