//! The errors that reach the program.
#![expect(unsafe_code)]

use std::any::Any;
use std::fmt::Display;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::ErrorCode;

/// The code of an error whose type has none.
pub const NATIVE: &str = "ERR_NATIVE";
/// The code of a panic.
pub const NATIVE_PANIC: &str = "ERR_NATIVE_PANIC";

unsafe extern "C-unwind" {
    /// Throws an `Error` of the program with copies of its message and its code.
    fn rt_ffi_throw(message: *const u8, message_length: usize, code: *const u8, code_length: usize) -> !;
}

/// An error for the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thrown {
    /// Its message.
    pub message: String,
    /// Its code.
    pub code: String,
}

impl Thrown {
    /// The error of a panic.
    #[must_use]
    pub fn of_panic(payload: &(dyn Any + Send)) -> Self {
        let text = payload.downcast_ref::<&str>().copied();
        let text = text.or_else(|| payload.downcast_ref::<String>().map(String::as_str));
        let message = text.unwrap_or("the native function panicked").to_owned();
        Self { message, code: NATIVE_PANIC.to_owned() }
    }

    /// Throws it.
    pub fn throw(&self) -> ! {
        // SAFETY: the runtime copies both texts before it throws.
        unsafe { rt_ffi_throw(self.message.as_ptr(), self.message.len(), self.code.as_ptr(), self.code.len()) }
    }
}

/// The error of a `Result`, whose code is found with [`WithCode`] or [`WithoutCode`].
#[derive(Debug)]
pub struct Told<'a, E>(pub &'a E);

/// The error of a type with a code. The method call finds this one first.
pub trait WithCode {
    /// The error for the program.
    fn thrown(&self) -> Thrown;
}

impl<E: Display + ErrorCode> WithCode for Told<'_, E> {
    fn thrown(&self) -> Thrown {
        Thrown { message: self.0.to_string(), code: self.0.code().to_owned() }
    }
}

/// The error of any other type.
pub trait WithoutCode {
    /// The error for the program.
    fn thrown(&self) -> Thrown;
}

impl<E: Display> WithoutCode for &Told<'_, E> {
    fn thrown(&self) -> Thrown {
        Thrown { message: self.0.to_string(), code: NATIVE.to_owned() }
    }
}

/// Runs `call`, and gives a panic as an error.
pub(crate) fn caught<T>(call: impl FnOnce() -> Result<T, Thrown>) -> Result<T, Thrown> {
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_else(|payload| Err(Thrown::of_panic(&*payload)))
}

/// Runs the function of the author. Its error or its panic is thrown in the program, which never sees a frame of Rust
/// unwind.
pub fn guarded<T>(call: impl FnOnce() -> Result<T, Thrown>) -> T {
    match caught(call) {
        Ok(value) => value,
        Err(thrown) => thrown.throw(),
    }
}
