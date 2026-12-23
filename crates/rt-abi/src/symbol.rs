//! The symbols (019 FR-001): each is an object that is equal to itself only, with the text that describes it. The
//! well-known ones, such as `Symbol.iterator`, are in read-only memory, so every core has the same.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::ptr::NonNull;

use rt_gc::header::Header;
use rt_gc::object::kind;
use rt_gc::{Heap, OutOfMemory};

use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error};
use crate::layouts::undefined;
use crate::string_object::Literal;
use crate::unwind::throwing;

/// A symbol.
#[derive(Debug)]
#[repr(C, align(16))]
pub struct SymbolObject {
    /// The header, of kind [`SYMBOL`](kind::SYMBOL).
    pub header: Header,
    /// The string that describes it, or `undefined`.
    pub description: *mut u8,
}

// SAFETY: only those in read-only memory are shared, and nobody writes them or the literals they point to.
unsafe impl Sync for SymbolObject {}

const fn known(description: *mut u8) -> SymbolObject {
    SymbolObject { header: Header::immortal(kind::SYMBOL), description }
}

/// The well-known symbols, in the order of the numbers that compiled code has for them.
macro_rules! well_known {
    ($($text:literal),* $(,)?) => {
        /// What describes each well-known symbol, by its number.
        pub const WELL_KNOWN: &[&str] = &[$($text),*];
        static KNOWN: [SymbolObject; WELL_KNOWN.len()] = [$({
            static TEXT: Literal<{ $text.len() }> = Literal::ascii($text.as_bytes().first_chunk().unwrap());
            known(TEXT.object())
        }),*];
    };
}

well_known![
    "Symbol.asyncDispose",
    "Symbol.asyncIterator",
    "Symbol.dispose",
    "Symbol.hasInstance",
    "Symbol.isConcatSpreadable",
    "Symbol.iterator",
    "Symbol.match",
    "Symbol.matchAll",
    "Symbol.replace",
    "Symbol.search",
    "Symbol.species",
    "Symbol.split",
    "Symbol.toPrimitive",
    "Symbol.toStringTag",
    "Symbol.unscopables",
];

/// A new symbol of the heap that `description`, a string or `undefined`, describes.
///
/// # Errors
///
/// [`OutOfMemory`] when the heap has no room.
pub fn new_symbol(description: NonNull<u8>) -> Result<NonNull<u8>, OutOfMemory> {
    let is_text = description.as_ptr() != undefined();
    let handle = is_text.then(|| Heap::root(description));
    let symbol = Heap::try_alloc(kind::SYMBOL, size_of::<SymbolObject>())?;
    // SAFETY: a new object of the size of a symbol, whose header the heap wrote.
    unsafe { (*symbol.cast::<SymbolObject>().as_ptr()).description = description.as_ptr() };
    drop(handle);
    Ok(symbol)
}

extern "C" fn symbol_new(description: *mut u8) -> *mut u8 {
    or_throw(new_symbol(object(description)), memory_error)
}

throwing! {
    /// A new symbol that `description`, a string or `undefined`, describes.
    fn rt_symbol_new(description: *mut u8) -> *mut u8 = symbol_new;
}

/// The well-known symbol of number `which`.
///
/// # Panics
///
/// When there is none: the table of the compiler is wrong.
#[unsafe(no_mangle)]
pub extern "C" fn rt_symbol_known(which: u32) -> *mut u8 {
    std::ptr::from_ref(&KNOWN[which as usize]).cast_mut().cast()
}

extern "C" fn symbol_convert_fail(is_number: u32) -> usize {
    let kind = if is_number == 0 { "string" } else { "number" };
    let message = format!("Cannot convert a Symbol value to a {kind}");
    thrown(error(ErrorClass::Type, "ERR_SYMBOL_CONVERSION", &message)).addr()
}

throwing! {
    /// Throws the error of a symbol where a string is needed, or a number when `is_number` is not 0.
    fn rt_symbol_convert_fail(is_number: u32) -> () = symbol_convert_fail;
}

pub(crate) fn symbol_entry_points() -> [EntryPoint; 3] {
    named![rt_symbol_new, rt_symbol_known, rt_symbol_convert_fail]
}
