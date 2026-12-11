//! A program on the engine builds as a static musl executable with no dynamic section and runs
//! (002 FR-004): it starts its reactors, serves a TCP connection on the POSIX stack, and counts
//! the unwinds of its reactors. The ELF program headers are read here, without a crate for it: a `PT_DYNAMIC`
//! or `PT_INTERP` header means the executable needs a dynamic loader.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PT_DYNAMIC: u32 = 2;
const PT_INTERP: u32 = 3;

/// The types of the program headers of a 64-bit little-endian ELF file.
fn program_header_types(elf: &[u8]) -> Vec<u32> {
    assert_eq!(&elf[..4], b"\x7fELF", "an ELF file");
    assert_eq!(elf[4], 2, "64-bit");
    assert_eq!(elf[5], 1, "little-endian");
    let u16_at = |at: usize| u16::from_le_bytes([elf[at], elf[at + 1]]) as usize;
    let u64_at =
        |at: usize| u64::from_le_bytes(elf[at..at + 8].try_into().expect("8 bytes")) as usize;
    let (offset, size, count) = (u64_at(0x20), u16_at(0x36), u16_at(0x38));
    (0..count)
        .map(|i| {
            u32::from_le_bytes(
                elf[offset + i * size..offset + i * size + 4].try_into().expect("4 bytes"),
            )
        })
        .collect()
}

fn musl_target() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64-unknown-linux-musl"
    } else {
        "aarch64-unknown-linux-musl"
    }
}

/// Builds example `name` for the musl target of the host, with the release profile (the shape
/// that ships, which aborts on a panic) or the development one (which unwinds).
///
/// The tests of this file run in parallel, and two `cargo` processes on one build directory can
/// wait on each other's locks for ever, so the builds take turns.
fn build_example(name: &str, release: bool) -> PathBuf {
    static ONE_BUILD_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ONE_BUILD_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target_dir = root.join("target/static-musl");
    let status = Command::new("cargo")
        .current_dir(&root)
        .env_remove("RUSTFLAGS")
        .env("CARGO_TARGET_DIR", &target_dir)
        .args(["build", "--quiet", "-p", "rt-engine", "--example", name, "--target", musl_target()])
        .args(release.then_some("--release"))
        .status()
        .expect("cargo runs");
    assert!(status.success(), "the musl build of {name} failed");
    let profile = if release { "release" } else { "debug" };
    target_dir.join(musl_target()).join(profile).join("examples").join(name)
}

#[test]
fn an_engine_program_is_a_static_executable_that_runs() {
    let exe = build_example("hello_world", true);
    let types = program_header_types(&std::fs::read(&exe).expect("executable"));
    assert!(!types.contains(&PT_DYNAMIC), "dynamic section in {}", exe.display());
    assert!(!types.contains(&PT_INTERP), "interpreter in {}", exe.display());
    let out = Command::new(&exe).args(["--smp", "1"]).output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn the_elf_reader_finds_the_headers_of_a_dynamic_program() {
    let types = program_header_types(&std::fs::read("/bin/sh").expect("/bin/sh"));
    assert!(types.contains(&PT_INTERP), "a dynamic program has an interpreter header");
}

#[test]
fn a_static_executable_counts_the_unwinds_of_its_reactors() {
    // The release profile aborts on a panic: only a development build unwinds.
    let exe = build_example("unwind_count", false);
    let out = Command::new(&exe).args(["--smp", "1"]).output().expect("runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", String::from_utf8_lossy(&out.stderr));
    assert!(stdout.contains("unwinds counted: 1"), "{stdout}");
}

#[test]
fn a_static_executable_serves_a_tcp_connection() {
    let exe = build_example("echo", true);
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .expect("a free port")
        .port();
    let mut server = Command::new(&exe)
        .args(["--smp", "1"])
        .env("ECHO_PORT", port.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .expect("starts");
    let mut ready = String::new();
    BufReader::new(server.stdout.as_mut().expect("stdout")).read_line(&mut ready).expect("a line");
    assert_eq!(ready.trim(), "listening");
    let mut client = TcpStream::connect(("127.0.0.1", port)).expect("connects");
    client.write_all(b"static echo").expect("writes");
    client.shutdown(std::net::Shutdown::Write).expect("half-closes");
    let mut echoed = Vec::new();
    client.read_to_end(&mut echoed).expect("reads");
    assert_eq!(echoed, b"static echo");
    assert!(server.wait().expect("exits").success());
}
