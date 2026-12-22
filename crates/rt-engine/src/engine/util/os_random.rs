//! Random bytes from the kernel.
//!
//! [`fill`] calls `getrandom(2)`, which needs no file: a container or a `chroot` may have no
//! `/dev/urandom`.

use std::ffi::{c_uint, c_void};
use std::io;

unsafe extern "C" {
    fn getrandom(buf: *mut c_void, len: usize, flags: c_uint) -> isize;
}

/// Fills `buf` with random bytes.
///
/// # Errors
///
/// Returns the error of `getrandom(2)`. An interrupted call is repeated.
pub fn fill(mut buf: &mut [u8]) -> io::Result<()> {
    while !buf.is_empty() {
        // SAFETY: the pointer and the length are those of `buf`, which is writable and outlives the
        // call; the kernel writes at most `len` bytes.
        let count = unsafe { getrandom(buf.as_mut_ptr().cast(), buf.len(), 0) };
        match usize::try_from(count) {
            Ok(count) => buf = buf.split_at_mut(count).1,
            Err(_) => {
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
        }
    }
    Ok(())
}
