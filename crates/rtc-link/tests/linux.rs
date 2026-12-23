//! Executables linked with the runtime, run on Linux (FR-003, FR-005, FR-010, FR-011). The test makes a toolchain with
//! the crate `rt-start` and the C library of the pinned Rust, and a program that writes a line when its modules start.

#![cfg(target_os = "linux")]

mod common;
#[path = "common/image.rs"]
mod image;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::Folder;
use image::{manifest, section};
use rt_cldr::{BUNDLES, Bundles};
use rt_names::{LINUX_ARM64, LINUX_X64, Target};
use rt_std_lang::intl::service::Data;
use rtc_link::dist::{DebugInfo, Dist};
use rtc_link::inputs::{Libc, Program, Toolchain, inputs};
use rtc_link::link::Link;
use rtc_link::sections::Sections;

/// The objects of 012 and 017: a type for the collector, the initializers, no module binding and the table of lines.
const PROGRAM: &str = r#"
#![no_std]
#[used]
#[unsafe(link_section = ".rt_types")]
static TYPES: [u32; 6] = [1, 300, 24, 2, 8, 17];
/// A table of lines without functions or files.
#[unsafe(no_mangle)]
static rt_program_lines: [u32; 5] = [u32::from_le_bytes(*b"RTLN"), 2, 20, 0, 20];
unsafe extern "C" {
    fn write(file: i32, bytes: *const u8, len: usize) -> isize;
}
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rt_program_init() -> *mut u8 {
    unsafe { write(1, b"started\n".as_ptr(), 8) };
    core::ptr::null_mut()
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_program_roots(_visit: usize, _context: usize) {}
/// It answers no request.
#[unsafe(no_mangle)]
static rt_program_handler: usize = 0;
#[unsafe(no_mangle)]
static rt_program_settings: [u8; 1] = [0];
"#;

const SBOM: &str = r#"{"bomFormat":"CycloneDX"}"#;

fn target() -> Target {
    if cfg!(target_arch = "x86_64") { LINUX_X64 } else { LINUX_ARM64 }
}

fn triple(libc: Libc) -> &'static str {
    match libc {
        Libc::Musl => target().musl_triple,
        Libc::Gnu => target().gnu_triple,
    }
}

fn done(command: &mut Command) -> Output {
    let output = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(output.status.success(), "{command:?}: {}", String::from_utf8_lossy(&output.stderr));
    output
}

/// Builds `rt-start` for a C library. The two builds share the folder between the tests of this file.
fn runtime(libc: Libc) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rt-start");
    let build = ["build", "--release", "--package", "rt-start", "--target", triple(libc), "--target-dir"];
    done(Command::new(env!("CARGO")).args(build).arg(&folder).current_dir(env!("CARGO_MANIFEST_DIR")));
    folder.join(triple(libc)).join("release/librt_start.a")
}

/// Builds the program in `folder` and gives where its executable is.
fn build(folder: &Folder, libc: Libc, debug: DebugInfo) -> Dist {
    let copy = |from: &Path, to: String| folder.write(&to, &std::fs::read(from).expect("a file to copy"));
    copy(&runtime(libc), format!("lib/rt/{}-{}/librt_runtime.a", target().name, libc.name()));
    let sysroot = done(Command::new("rustc").args(["--print", "sysroot"])).stdout;
    let sysroot = PathBuf::from(String::from_utf8(sysroot).expect("a path").trim());
    let musl = sysroot.join("lib/rustlib").join(target().musl_triple).join("lib/self-contained");
    for name in ["rcrt1.o", "crti.o", "crtn.o", "libc.a", "libunwind.a"] {
        copy(&musl.join(name), format!("sysroot/musl-{}/lib/{name}", target().name));
    }
    let source = folder.write("program.rs", PROGRAM.as_bytes());
    let object = folder.path().join("program.o");
    let options = ["--edition=2024", "--crate-type=lib", "--emit=obj", "-Cpanic=abort", "--target", triple(libc)];
    done(Command::new("rustc").args(options).arg("-o").arg(&object).arg(source));

    let program = Program { application: vec![object], ..Program::default() };
    let toolchain = Toolchain::new(folder.path());
    let files = inputs(&toolchain, target(), libc, &program, Path::new("/")).expect("every file");
    let manifest = manifest(target(), libc);
    let sections = Sections { sbom: SBOM, licenses: "The licenses\n", locales: &locales(), ..Sections::default() };
    let dist = Dist::new(folder.path().join("dist"), "hello");
    let link = Link::read(files, &manifest, sections).expect("the files");
    let linked = link.run(debug.option(&dist.debug_name())).expect("a program");
    dist.write(&linked, SBOM).expect("written");
    dist
}

/// The data of a program with the locales `en` and `es`.
fn locales() -> Vec<u8> {
    let bundles = Bundles::new(BUNDLES).expect("the data").select(&["en", "es"]);
    Data { bundles: &bundles, collation_root: b"", collation_locales: b"", usual: "es" }.to_section()
}

/// Runs the executable without the variables of this process, and gives what it writes.
fn run(dist: &Dist, argument: Option<&str>) -> String {
    let mut command = Command::new(dist.executable());
    command.args(argument).env_clear().env("RT_CORES", "2");
    String::from_utf8(done(&mut command).stdout).expect("text")
}

fn check(name: &str, libc: Libc) {
    let folder = Folder::new(name);
    let dist = build(&folder, libc, DebugInfo::Split);
    assert_eq!(run(&dist, None), "started\n".repeat(2), "each core initializes the modules");
    assert_eq!(run(&dist, Some("serve")), "started\n".repeat(2), "the argument is of the program");
    let manifest = std::fs::read_to_string(dist.manifest()).expect("the manifest");
    assert_eq!(run(&dist, Some("--rt-info")).trim_end(), manifest);
    assert_eq!(run(&dist, Some("--rt-sbom")).trim_end(), SBOM);
    assert_eq!(run(&dist, Some("--rt-licenses")), "The licenses\n");
    let executable = std::fs::read(dist.executable()).expect("the executable");
    assert_eq!(section(&executable, ".rt_locales"), Some(locales()));
    assert_eq!(section(&executable, ".interp").is_some(), libc == Libc::Gnu);
}

#[test]
fn a_static_executable_starts() {
    check("linux-musl", Libc::Musl);
}

#[test]
fn an_executable_for_glibc_starts() {
    check("linux-gnu", Libc::Gnu);
}

#[test]
fn two_folders_give_the_same_executable() {
    let folders = ["linux-one", "linux-another-folder"].map(Folder::new);
    let [one, another] = folders.each_ref().map(|folder| {
        let dist = build(folder, Libc::Musl, DebugInfo::Strip);
        std::fs::read(dist.executable()).expect("the executable")
    });
    assert!(one == another, "the bytes depend on the folder");
}
