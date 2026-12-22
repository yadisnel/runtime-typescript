//! The startup object of the executables of rt (013 FR-005): `librt_runtime.a` of the toolchain is this crate with
//! everything it uses. It installs the allocator of the engine, and its `main` gives `rt-runtime` the arguments, the
//! sections that the linker joined and the function that initializes the modules. It holds `unsafe` because it takes
//! from C and from the linker what Rust cannot check (D-066); what to do with it is in `rt_runtime::start`.

#![cfg(target_os = "linux")]

use std::ffi::{CStr, OsStr, OsString, c_char, c_int};
use std::os::unix::ffi::OsStrExt as _;

use rt_runtime::start::{self, Image};

rt_runtime::use_engine_allocator!();

/// `SIGPIPE` of `<signal.h>`.
const SIGPIPE: c_int = 13;
/// `SIG_IGN` of `<signal.h>`.
const SIG_IGN: usize = 1;

unsafe extern "C" {
    #[link_name = "__start_.rt_manifest"]
    static MANIFEST_START: u8;
    #[link_name = "__stop_.rt_manifest"]
    static MANIFEST_STOP: u8;
    #[link_name = "__start_.rt_types"]
    static TYPES_START: u32;
    #[link_name = "__stop_.rt_types"]
    static TYPES_STOP: u32;

    fn signal(number: c_int, handler: usize) -> usize;
}

unsafe extern "C-unwind" {
    /// Defined by the compiled program: calls the function that initializes each module, in order (009 FR-015).
    safe fn rt_program_init();
}

/// The values between the two symbols that the linker defines for a section.
///
/// # Safety
///
/// Both are the limits of one section of the executable, which nothing writes, that holds values of `T` at its
/// alignment; or they are equal.
unsafe fn between<T>(start: *const T, stop: *const T) -> &'static [T] {
    let len = (stop.addr() - start.addr()) / size_of::<T>();
    if len == 0 {
        return &[];
    }
    // SAFETY: the caller says that `len` values start here, and the sections of an executable are there until the end.
    unsafe { std::slice::from_raw_parts(start, len) }
}

/// The arguments that C gives to `main`.
///
/// # Safety
///
/// `values` has `count` pointers to strings that end in zero.
unsafe fn arguments(count: c_int, values: *const *const c_char) -> Vec<OsString> {
    (0..usize::try_from(count).unwrap_or(0))
        .map(|at| {
            // SAFETY: the caller says that there are `count` strings.
            let text = unsafe { CStr::from_ptr(*values.add(at)) };
            OsStr::from_bytes(text.to_bytes()).to_owned()
        })
        .collect()
}

/// The function that `_start` of the C library calls.
///
/// # Safety
///
/// Only the C library calls it, once, with the arguments of the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(count: c_int, values: *const *const c_char) -> c_int {
    // SAFETY: C gives `main` the arguments of the process.
    start::set_arguments(unsafe { arguments(count, values) });
    // The `main` that Rust writes does this for its programs: a write to a closed peer fails with `EPIPE`.
    // SAFETY: no other thread exists yet, and ignoring a signal runs no code.
    unsafe { signal(SIGPIPE, SIG_IGN) };
    // SAFETY: `rt-link` defines each pair as the limits of a read-only section, or both as the same address when no
    // object has it. `.rt_types` has words of 32 bits aligned to 4 (`contracts/sections.md`).
    let image = unsafe {
        Image {
            manifest: between(&raw const MANIFEST_START, &raw const MANIFEST_STOP),
            types: between(&raw const TYPES_START, &raw const TYPES_STOP),
        }
    };
    start::run(image, || rt_program_init())
}
