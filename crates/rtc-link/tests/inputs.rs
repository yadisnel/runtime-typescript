//! The files of a link, in their order, and the errors when one is missing (FR-002, FR-006).

mod common;

use std::path::{Path, PathBuf};

use common::Folder;
use rt_names::{LINUX_ARM64, LINUX_X64};
use rtc_diag::Code;
use rtc_link::inputs::{Input, Kind, Libc, Program, Reason, Toolchain, glibc, inputs, loader};

const MUSL: [&str; 5] = ["rcrt1.o", "crti.o", "crtn.o", "libc.a", "libunwind.a"];

/// A toolchain for musl on `linux-x64` with one module and one crate of the standard library.
fn toolchain(folder: &Folder) -> Toolchain {
    for name in MUSL {
        folder.write(&format!("sysroot/musl-linux-x64/lib/{name}"), b"");
    }
    for libc in ["musl", "gnu"] {
        for name in ["librt_runtime.a", "librt_std_http.a", "std/http.o", "std/http-client.o"] {
            folder.write(&format!("lib/rt/linux-x64-{libc}/{name}"), b"");
        }
    }
    Toolchain::new(folder.path())
}

fn program() -> Program {
    Program {
        application: vec![PathBuf::from("a.o"), PathBuf::from("b.o")],
        std_modules: vec!["http".to_owned(), "http/client".to_owned()],
        std_crates: vec!["rt-std-http".to_owned()],
        sections: Some(PathBuf::from("rt.o")),
        ffi: vec![PathBuf::from("libimage.a")],
        ..Program::default()
    }
}

fn names(inputs: &[Input]) -> Vec<&str> {
    inputs.iter().map(|input| input.path.file_name().and_then(|name| name.to_str()).expect("a name")).collect()
}

#[test]
fn the_files_of_a_static_executable_in_their_order() {
    let folder = Folder::new("inputs-musl");
    let found =
        inputs(&toolchain(&folder), LINUX_X64, Libc::Musl, &program(), Path::new("/")).expect("nothing missing");
    let expected = [
        "rcrt1.o",
        "crti.o",
        "a.o",
        "b.o",
        "http.o",
        "http-client.o",
        "rt.o",
        "librt_std_http.a",
        "libimage.a",
        "librt_runtime.a",
        "libunwind.a",
        "libc.a",
        "crtn.o",
    ];
    assert_eq!(names(&found), expected);
    let reasons: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(reasons[2], "a.o (module of the application)");
    for (at, reason) in [
        (0, "startup of the C library"),
        (4, "module of the standard library"),
        (6, "sections added by rt"),
        (7, "native part of the standard library"),
        (8, "imported crate"),
        (9, "runtime"),
        (10, "unwinder"),
        (11, "C library"),
    ] {
        assert!(reasons[at].ends_with(&format!("({reason})")), "{}", reasons[at]);
    }
    assert_eq!(found[0].kind, Kind::Crt);
    assert_eq!(found[11].kind, Kind::Archive);
}

#[test]
fn a_target_the_toolchain_lacks_is_one_error() {
    let folder = Folder::new("inputs-target");
    let errors =
        inputs(&toolchain(&folder), LINUX_ARM64, Libc::Musl, &program(), Path::new("/")).expect_err("no arm64");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, Code::BuildTargetMissing.name());
    assert!(errors[0].message.contains("no files for `linux-arm64`"), "{}", errors[0].message);
    assert!(errors[0].help.as_deref().is_some_and(|help| help.contains("`rt upgrade`")));
}

#[test]
fn each_missing_file_is_an_error() {
    let folder = Folder::new("inputs-files");
    let toolchain = toolchain(&folder);
    let missing = ["sysroot/musl-linux-x64/lib/libc.a", "lib/rt/linux-x64-musl/std/http.o"];
    for file in missing {
        std::fs::remove_file(folder.path().join(file)).expect("the file");
    }
    let errors = inputs(&toolchain, LINUX_X64, Libc::Musl, &program(), Path::new("/")).expect_err("two files");
    let messages: Vec<&str> = errors.iter().map(|error| error.message.as_str()).collect();
    assert_eq!(messages.len(), 2);
    assert!(messages[0].contains("http.o") && messages[1].contains("libc.a"), "{messages:?}");
}

#[test]
fn a_c_library_goes_inside_or_is_an_error_with_musl() {
    let folder = Folder::new("inputs-ffi");
    let toolchain = toolchain(&folder);
    folder.write("static/libpq.a", b"");
    folder.write("static/libssl.so", b"");
    let program = Program {
        ffi_libraries: vec!["pq".to_owned(), "ssl".to_owned()],
        ffi_search: vec![folder.path().join("static")],
        ..Program::default()
    };
    let errors = inputs(&toolchain, LINUX_X64, Libc::Musl, &program, Path::new("/")).expect_err("ssl is shared");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, Code::BuildDynamicLib.name());
    assert_eq!(errors[0].message, "a crate needs the C library `ssl`, and there is no `libssl.a`");
    assert!(errors[0].help.as_deref().is_some_and(|help| help.contains("`--libc gnu`")));
}

/// A glibc system as Debian installs it.
fn debian(folder: &Folder) -> PathBuf {
    for name in ["Scrt1.o", "crti.o", "crtn.o", "libc_nonshared.a", "libssl.so", "libm.so.6", "libc.so.6"] {
        folder.write(&format!("system/usr/lib/x86_64-linux-gnu/{name}"), b"");
    }
    folder.write("system/lib/x86_64-linux-gnu/libgcc_s.so.1", b"");
    folder.write("system/lib64/ld-linux-x86-64.so.2", b"");
    folder.path().join("system")
}

#[test]
fn a_glibc_executable_needs_the_libraries_of_the_system() {
    let folder = Folder::new("inputs-gnu");
    let (toolchain, system) = (toolchain(&folder), debian(&folder));
    let program = Program { ffi_libraries: vec!["ssl".to_owned()], ..Program::default() };
    let found = inputs(&toolchain, LINUX_X64, Libc::Gnu, &program, &system).expect("nothing missing");
    let expected = [
        "Scrt1.o",
        "crti.o",
        "libssl.so",
        "librt_runtime.a",
        "libgcc_s.so.1",
        "libm.so.6",
        "libc.so.6",
        "libc_nonshared.a",
        "ld-linux-x86-64.so.2",
        "crtn.o",
    ];
    assert_eq!(names(&found), expected);
    assert_eq!((found[2].kind, found[2].reason), (Kind::Shared, Reason::Ffi));

    let program = Program { ffi_libraries: vec!["pq".to_owned()], ..Program::default() };
    std::fs::remove_file(system.join("usr/lib/x86_64-linux-gnu/libc.so.6")).expect("the file");
    let errors = inputs(&toolchain, LINUX_X64, Libc::Gnu, &program, &system).expect_err("pq and libc");
    assert_eq!(errors[0].message, "a crate needs the C library `pq`, and it is not installed");
    assert!(errors[1].message.contains("libc.so.6"), "{}", errors[1].message);
}

#[test]
fn a_system_without_development_files_says_which_package_has_them() {
    let folder = Folder::new("inputs-no-gnu");
    let toolchain = toolchain(&folder);
    folder.write("system/usr/lib/libz.so", b"");
    let errors =
        inputs(&toolchain, LINUX_X64, Libc::Gnu, &program(), &folder.path().join("system")).expect_err("no crt");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].help.as_deref().is_some_and(|help| help.contains("libc6-dev")));
}

#[test]
fn the_folder_and_the_loader_of_glibc_depend_on_the_system_and_the_target() {
    let folder = Folder::new("inputs-glibc");
    assert_eq!(glibc(folder.path(), LINUX_ARM64), None);
    folder.write("usr/lib/Scrt1.o", b"");
    assert_eq!(glibc(folder.path(), LINUX_ARM64), Some(folder.path().join("usr/lib")));
    folder.write("usr/lib64/Scrt1.o", b"");
    assert_eq!(glibc(folder.path(), LINUX_ARM64), Some(folder.path().join("usr/lib64")));
    folder.write("usr/lib/aarch64-linux-gnu/Scrt1.o", b"");
    assert_eq!(glibc(folder.path(), LINUX_ARM64), Some(folder.path().join("usr/lib/aarch64-linux-gnu")));
    assert_eq!(loader(LINUX_X64), "/lib64/ld-linux-x86-64.so.2");
    assert_eq!(loader(LINUX_ARM64), "/lib/ld-linux-aarch64.so.1");
}
