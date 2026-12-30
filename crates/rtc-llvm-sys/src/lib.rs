//! The functions of LLVM-C that rt calls (052 FR-008, D-052), with a safe layer over them: read a module, join it with
//! others, optimize it and give its machine code. rt writes its modules as the text of LLVM IR, so LLVM itself checks
//! them when it reads them, and few functions are enough.
#![deny(unsafe_code)]

use std::path::{Path, PathBuf};

mod ffi;

pub use ffi::table::{DECLARATIONS, Declaration};
pub use ffi::{Context, Form, Linkage, Llvm, Machine, MachineOptions, Module, PassOptions, Symbol, VERSION};

/// The program `name` of LLVM that the pinned `rustc` has, as `llvm-profdata`, when this crate loads its library.
#[must_use]
pub fn tool(name: &str) -> Option<PathBuf> {
    let sysroot = Path::new(option_env!("RT_LLVM_LIBRARY")?).parent()?.parent()?;
    let targets = std::fs::read_dir(sysroot.join("lib/rustlib")).ok()?;
    let mut found: Vec<PathBuf> = targets.flatten().map(|target| target.path().join("bin").join(name)).collect();
    found.sort();
    found.into_iter().find(|path| path.is_file())
}
