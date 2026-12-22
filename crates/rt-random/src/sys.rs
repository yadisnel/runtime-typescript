//! The call to the kernel, the only `unsafe` of the crate (D-070).
#![expect(unsafe_code, reason = "getrandom(2), in the module that D-070 allows")]

use std::io;

/// Writes random bytes at the start of `buf` and says how many.
#[cfg(target_os = "linux")]
pub fn random(buf: &mut [u8]) -> io::Result<usize> {
    unsafe extern "C" {
        fn getrandom(buf: *mut u8, len: usize, flags: std::ffi::c_uint) -> isize;
    }
    // SAFETY: the pointer and the length are those of a buffer that this function may write, and the kernel writes no
    // more than `len` bytes.
    let count = unsafe { getrandom(buf.as_mut_ptr(), buf.len(), 0) };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}

/// The most bytes that `getentropy` gives in a call.
#[cfg(not(target_os = "linux"))]
const MAX_LEN: usize = 256;

/// Writes random bytes at the start of `buf` and says how many. macOS, where the tests also run, has `getentropy`.
#[cfg(not(target_os = "linux"))]
pub fn random(buf: &mut [u8]) -> io::Result<usize> {
    unsafe extern "C" {
        fn getentropy(buf: *mut u8, len: usize) -> std::ffi::c_int;
    }
    let len = buf.len().min(MAX_LEN);
    // SAFETY: the pointer is that of a buffer that this function may write, and `len` is not over its length.
    match unsafe { getentropy(buf.as_mut_ptr(), len) } {
        0 => Ok(len),
        _ => Err(io::Error::last_os_error()),
    }
}
