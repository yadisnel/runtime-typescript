//! The objects that a loaded program made, read by what their headers say (015 FR-006).

use std::ptr::NonNull;

use rt_abi::array::Array;
use rt_abi::object::{header, kind};
use rt_abi::string_object::bytes;
use rt_abi::{backtrace, bigint};
use rt_gc::type_info::TypeInfo;

use crate::Program;

/// An object of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Object {
    /// The bytes of a string, in WTF-8.
    Text(Vec<u8>),
    /// The decimal digits of a `bigint` that does not fit in its word.
    Digits(String),
    /// An array.
    Array {
        /// The id of its type.
        type_id: u32,
        /// Whether it is the bytes of an `ArrayBuffer`.
        is_buffer: bool,
        /// How many elements it has.
        length: usize,
        /// The bytes of its elements.
        elements: Vec<u8>,
    },
    /// An object of a shape.
    Shaped {
        /// The id of its type.
        type_id: u32,
        /// Its bytes, the header included.
        bytes: Vec<u8>,
    },
    /// An object that only the runtime reads, of this type.
    Internal(u32),
}

/// The object at `address`.
fn at(address: u64) -> NonNull<u8> {
    let address = usize::try_from(address).expect("an address");
    NonNull::new(std::ptr::with_exposed_provenance_mut(address)).expect("an object")
}

/// The bytes of the elements of `array`, and whether they are those of an `ArrayBuffer`.
///
/// # Safety
///
/// `array` is a live array.
unsafe fn elements(array: &Array) -> (Vec<u8>, bool) {
    let Some(buffer) = array.buffer() else { return (Vec::new(), false) };
    // SAFETY: the caller's contract: the buffer is alive and has room for the elements in use.
    unsafe {
        let head = buffer.as_ref();
        let size = usize::try_from(array.length).expect("a length") * head.elem_size as usize;
        let is_bytes = array.header.type_id() == kind::ARRAY && head.elem_type == kind::RAW;
        (std::slice::from_raw_parts(array.elements, size).to_vec(), is_bytes)
    }
}

impl Program {
    /// Calls `name`, a function that takes and throws nothing and gives an object, inside [`Program::run`], and gives
    /// the address of the object.
    ///
    /// # Panics
    ///
    /// When there is no such function.
    #[must_use]
    pub fn give(&self, name: &str) -> u64 {
        // SAFETY: the caller names a function of this type.
        let function =
            unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn() -> *mut u8>(self.function(name)) };
        function().expose_provenance() as u64
    }

    /// The object at `address`, which a live object of the program holds or [`Program::give`] gave.
    ///
    /// # Panics
    ///
    /// When `address` is null.
    #[must_use]
    pub fn object(&self, address: u64) -> Object {
        let object = at(address);
        // SAFETY: the caller gives the address of a live object, which its header describes.
        unsafe {
            let type_id = header(object).type_id();
            match type_id {
                kind::STRING => Object::Text(bytes(object).to_vec()),
                kind::BIGINT => Object::Digits(bigint::to_string(address, 10).expect("a short number")),
                _ if TypeInfo::places(type_id).first().is_some_and(|size| *size != 0) => {
                    let array = object.cast::<Array>().as_ref();
                    let (elements, is_buffer) = elements(array);
                    Object::Array { type_id, is_buffer, length: usize::try_from(array.length).unwrap_or(0), elements }
                }
                kind::ERROR.. => {
                    let size = TypeInfo::of(type_id).size as usize;
                    Object::Shaped { type_id, bytes: std::slice::from_raw_parts(object.as_ptr(), size).to_vec() }
                }
                _ => Object::Internal(type_id),
            }
        }
    }

    /// The name, the message and the stack of the error at `address`, with its causes.
    ///
    /// # Panics
    ///
    /// When `address` is null.
    #[must_use]
    pub fn stack_of(&self, address: u64) -> String {
        // SAFETY: the caller gives the address of a live error.
        unsafe { backtrace::stack(at(address)) }
    }
}
