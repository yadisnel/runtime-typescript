//! Finds LLVM (052 FR-008). With `RT_LLVM_DIR`, the folder that `scripts/build-llvm.sh` fills, its static libraries go in the
//! executable. Without it, the crate loads the library of the pinned `rustc` when a build asks for it, so nobody has to
//! build LLVM to work on rt.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The folder of a static LLVM.
const FOLDER: &str = "RT_LLVM_DIR";
/// The C++ library that LLVM needs: its name, `stdc++` when nobody says another.
const CXX: &str = "RT_LLVM_CXX";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed={FOLDER}");
    println!("cargo::rerun-if-env-changed={CXX}");
    println!("cargo::rustc-check-cfg=cfg(llvm_static)");
    if let Some(folder) = env::var_os(FOLDER) {
        link(Path::new(&folder));
    } else if let Some(library) = library_of_rustc() {
        println!("cargo::rustc-env=RT_LLVM_LIBRARY={}", library.display());
    }
}

/// The files of `folder`, in the order of their names.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> =
        fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path()).collect();
    files.sort();
    files
}

fn link(folder: &Path) {
    let libraries = folder.join("lib");
    println!("cargo::rerun-if-changed={}", libraries.display());
    println!("cargo::rustc-link-search=native={}", libraries.display());
    let mut count = 0;
    for file in files(&libraries).iter().filter(|file| file.extension() == Some(OsStr::new("a"))) {
        let name = file.file_stem().and_then(OsStr::to_str).and_then(|name| name.strip_prefix("libLLVM"));
        if let Some(name) = name {
            // `+whole-archive` is not needed, and the libraries name each other in any order.
            println!("cargo::rustc-link-lib=static:-bundle=LLVM{name}");
            count += 1;
        }
    }
    assert!(count > 0, "{FOLDER}: {} has no library of LLVM", libraries.display());
    println!("cargo::rustc-link-lib=static:-bundle={}", env::var(CXX).unwrap_or_else(|_| "stdc++".to_owned()));
    println!("cargo::rustc-cfg=llvm_static");
}

/// The library of LLVM that the compiler of this build has. On Linux `libLLVM-*.so` is a text for the linker, which the
/// system cannot load, and the library has its version after `.so`.
fn library_of_rustc() -> Option<PathBuf> {
    let output = Command::new(env::var_os("RUSTC")?).args(["--print", "sysroot"]).output().ok()?;
    let sysroot = String::from_utf8(output.stdout).ok()?;
    let is_llvm =
        |file: &PathBuf| file.file_name().and_then(OsStr::to_str).is_some_and(|name| name.starts_with("libLLVM"));
    let size = |file: &PathBuf| fs::metadata(file).map_or(0, |found| found.len());
    files(&Path::new(sysroot.trim()).join("lib")).into_iter().filter(is_llvm).max_by_key(size)
}
