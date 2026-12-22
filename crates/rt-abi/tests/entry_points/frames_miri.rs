//! What `frames.rs` gives, for Miri, which runs no assembly.

use std::ptr::NonNull;

use rt_abi::entry::rt_catch;

/// Runs `f` as inside the `catch`, under Miri, where an exception is a panic with its address.
pub fn caught<F: FnMut()>(f: F) -> Option<NonNull<u8>> {
    let thrown = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).err()?;
    let Ok(exception) = thrown.downcast::<usize>() else { panic!("a panic that is no exception") };
    // SAFETY: the exception an entry point threw, caught once.
    NonNull::new(unsafe { rt_catch(std::ptr::with_exposed_provenance_mut(*exception)) })
}
