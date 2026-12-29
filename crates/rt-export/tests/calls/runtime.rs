//! The part of the runtime that the shims call, with values that have the layouts of 010.

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::{ptr, slice};

use rt::shim::Value;

/// The bytes before those of a string.
const TEXT_FIELDS: usize = 32;

/// A string of the program.
pub struct Text(Vec<u64>);

impl Text {
    pub fn new(text: &str) -> Self {
        Self::with(text.as_bytes(), 0)
    }

    pub fn with(bytes: &[u8], flags: u32) -> Self {
        let mut words = vec![0_u64; (TEXT_FIELDS + bytes.len()).div_ceil(size_of::<u64>())];
        let length = u32::try_from(bytes.len()).expect("a short text");
        let start = words.as_mut_ptr().cast::<u8>();
        let field = |at: usize| start.wrapping_add(at).cast::<c_void>().cast::<u32>();
        // SAFETY: the words have room for the fields and the bytes.
        unsafe {
            field(8).write(length);
            field(16).write(flags);
            ptr::copy_nonoverlapping(bytes.as_ptr(), start.add(TEXT_FIELDS), bytes.len());
        }
        Self(words)
    }

    pub fn object(&self) -> *const u8 {
        self.0.as_ptr().cast()
    }
}

/// The fields of an array.
#[repr(C)]
struct Fields {
    header: u64,
    length: i64,
    capacity: i64,
    elements: *mut u8,
}

/// An array of `u8` of the program.
pub struct Array {
    fields: Box<Fields>,
    bytes: Vec<u8>,
}

impl Array {
    pub fn new(mut bytes: Vec<u8>) -> Self {
        let length = i64::try_from(bytes.len()).expect("a short array");
        let fields = Box::new(Fields { header: 0, length, capacity: length, elements: bytes.as_mut_ptr() });
        Self { fields, bytes }
    }

    /// An array that has never had an element.
    pub fn empty() -> Self {
        let fields = Box::new(Fields { header: 0, length: 0, capacity: 0, elements: ptr::null_mut() });
        Self { fields, bytes: Vec::new() }
    }

    /// The bytes of a value that is copied.
    pub fn of(value: &impl Value) -> Self {
        Self::new(rt::shim::encoded(value))
    }

    pub fn object(&self) -> *const u8 {
        ptr::from_ref(&*self.fields).cast()
    }

    pub fn length(&self) -> i64 {
        self.fields.length
    }

    pub fn elements(&mut self) -> &[u8] {
        &self.bytes
    }
}

/// What the crate gave.
pub fn taken(given: *mut u8) -> Vec<u8> {
    // SAFETY: only `given` makes these pointers.
    *unsafe { Box::from_raw(given.cast::<c_void>().cast::<Vec<u8>>()) }
}

fn given(start: *const u8, length: usize) -> *mut u8 {
    // SAFETY: the shims give the bytes of a text or of a list.
    let bytes = unsafe { slice::from_raw_parts(start, length) };
    Box::into_raw(Box::new(bytes.to_vec())).cast()
}

#[unsafe(no_mangle)]
extern "C-unwind" fn rt_ffi_text(start: *const u8, length: usize, _region: u8) -> *mut u8 {
    given(start, length)
}

#[unsafe(no_mangle)]
extern "C-unwind" fn rt_ffi_bytes(start: *const u8, length: usize, _region: u8) -> *mut u8 {
    given(start, length)
}

/// An error that the program would catch.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    pub code: String,
}

impl Error {
    pub fn new(message: &str, code: &str) -> Self {
        Self { message: message.to_owned(), code: code.to_owned() }
    }

    pub fn from_parts(message: (*const u8, usize), code: (*const u8, usize)) -> Self {
        let text = |(start, length)| String::from_utf8(taken(given(start, length))).expect("a text");
        Self { message: text(message), code: text(code) }
    }
}

#[unsafe(no_mangle)]
extern "C-unwind" fn rt_ffi_throw(message: *const u8, length: usize, code: *const u8, code_length: usize) -> ! {
    resume_unwind(Box::new(Error::from_parts((message, length), (code, code_length))))
}

/// The error that a call throws.
pub fn thrown(call: impl FnOnce()) -> Error {
    let payload = catch_unwind(AssertUnwindSafe(call)).expect_err("an error");
    *payload.downcast::<Error>().expect("an error of the program")
}
