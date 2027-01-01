//! The error objects the runtime makes: the classes of `contracts/api-errors.md` and the layout they share. They
//! are always in the heap: a `catch` may keep the error, and no analysis saw its allocation.

use std::mem::offset_of;
use std::ptr::NonNull;

use rt_gc::header::Header;
use rt_gc::object::{header, kind};
use rt_gc::type_info::{AMBIGUOUS, HELD_POINTER};
use rt_gc::{Heap, OutOfMemory, TypeInfo};

use crate::dynamic::{HELD_UNKNOWN, UnknownField};
use crate::layouts::{Vtable, undefined};
use crate::string_object::{self, Literal};

/// The built-in error classes, in the order of their type ids from [`kind::ERROR`] up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ErrorClass {
    /// `Error`.
    Error = 0,
    /// `TypeError`.
    Type = 1,
    /// `RangeError`.
    Range = 2,
    /// `SyntaxError`.
    Syntax = 3,
    /// `ReferenceError`.
    Reference = 4,
    /// `URIError`.
    Uri = 5,
    /// `EvalError`.
    Eval = 6,
    /// `AggregateError`, with `errors` after the common fields.
    Aggregate = 7,
    /// `SuppressedError`, with `error` and `suppressed` after the common fields.
    Suppressed = 8,
}

/// The fields every error starts with. The classes that extend `Error` go on after them.
#[derive(Debug)]
#[repr(C)]
pub struct ErrorObject {
    /// The header, with the type id of the class.
    pub header: Header,
    /// The vtable of the class. The tree of `Error` always has the pointer, so that the runtime can make errors
    /// without knowing the program; it is null while the program overrides nothing.
    pub vtable: *const Vtable,
    /// The bit 0 says that the error has the property `cause`, whatever its value.
    pub presence: u8,
    /// `name`, a string.
    pub name: *mut u8,
    /// `message`, a string.
    pub message: *mut u8,
    /// `cause`, any value.
    pub cause: UnknownField,
    /// `code`, a string or `undefined`.
    pub code: *mut u8,
    /// The return addresses [`rt_error_capture`](crate::entry::rt_error_capture) recorded, or null.
    pub trace: *mut u8,
}

const SIZE: u32 = 80;
/// The two words of the cause, which may be numbers, as the collector takes them.
const CAUSE: [u32; 2] = [0x30 | AMBIGUOUS, 0x38 | AMBIGUOUS];
/// The pointers of an error.
const COMMON: &[u32] = &[24, 32, CAUSE[0], CAUSE[1], 64, 72];
const AGGREGATE: &[u32] = &[24, 32, CAUSE[0], CAUSE[1], 64, 72, 80];
const SUPPRESSED: &[u32] = &[24, 32, CAUSE[0], CAUSE[1], 64, 72, 80, 88];
/// The offset of each field and how it holds its value: those of a `SuppressedError`, whose first ones are those of the
/// others.
const FIELDS: &[u32] = &[
    24,
    HELD_POINTER,
    32,
    HELD_POINTER,
    40,
    HELD_UNKNOWN,
    64,
    HELD_POINTER,
    72,
    HELD_POINTER,
    80,
    HELD_POINTER,
    88,
    HELD_POINTER,
];
const COMMON_FIELDS: usize = 5;
const _: () = assert!(size_of::<ErrorObject>() == SIZE as usize);
const _: () = assert!(offset_of!(ErrorObject, cause) == 40 && offset_of!(ErrorObject, trace) == 72);

/// The error thrown when there is no memory to make one, in read-only memory.
static OUT_OF_MEMORY: OutOfMemoryError = OutOfMemoryError(ErrorObject {
    header: Header::immortal(kind::ERROR + ErrorClass::Range as u32),
    vtable: std::ptr::null(),
    presence: 0,
    name: RANGE_ERROR.object(),
    message: NO_MEMORY.object(),
    cause: UnknownField::UNDEFINED,
    code: OUT_OF_MEMORY_CODE.object(),
    trace: std::ptr::null_mut(),
});
/// The message of the error of a disposal, the one of V8.
const SUPPRESSED_MESSAGE: &str = "An error was suppressed during disposal";
static RANGE_ERROR: Literal<10> = Literal::ascii(b"RangeError");
static NO_MEMORY: Literal<22> = Literal::ascii(b"The core has no memory");
static OUT_OF_MEMORY_CODE: Literal<17> = Literal::ascii(b"ERR_OUT_OF_MEMORY");

struct OutOfMemoryError(ErrorObject);

// SAFETY: immortal: nobody writes it or what it points to, so every core may read it.
unsafe impl Sync for OutOfMemoryError {}

impl ErrorClass {
    /// Every class, in the order of their type ids.
    pub const ALL: [Self; 9] = [
        Self::Error,
        Self::Type,
        Self::Range,
        Self::Syntax,
        Self::Reference,
        Self::Uri,
        Self::Eval,
        Self::Aggregate,
        Self::Suppressed,
    ];

    /// Its type id.
    #[must_use]
    pub const fn type_id(self) -> u32 {
        kind::ERROR + self as u32
    }

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Type => "TypeError",
            Self::Range => "RangeError",
            Self::Syntax => "SyntaxError",
            Self::Reference => "ReferenceError",
            Self::Uri => "URIError",
            Self::Eval => "EvalError",
            Self::Aggregate => "AggregateError",
            Self::Suppressed => "SuppressedError",
        }
    }

    const fn info(self) -> (u32, &'static [u32]) {
        match self {
            Self::Aggregate => (SIZE + 8, AGGREGATE),
            Self::Suppressed => (SIZE + 16, SUPPRESSED),
            _ => (SIZE, COMMON),
        }
    }
}

/// The fields of the errors that the runtime makes with the type `id`: the offset of each one and how it holds its value.
pub(crate) fn fields_of(id: u32) -> Option<&'static [u32]> {
    let class = ErrorClass::ALL.into_iter().find(|class| class.type_id() == id)?;
    let own = match class {
        ErrorClass::Aggregate => 1,
        ErrorClass::Suppressed => 2,
        _ => 0,
    };
    Some(&FIELDS[..2 * (COMMON_FIELDS + own)])
}

/// Whether `object` is of a class of errors: one of the runtime, or one that the program makes from them.
///
/// # Safety
///
/// `object` is live.
#[must_use]
pub unsafe fn is_error(object: NonNull<u8>) -> bool {
    // SAFETY: the caller's contract.
    let id = unsafe { header(object) }.type_id();
    ErrorClass::ALL.into_iter().any(|class| class.type_id() == id) || TypeInfo::is_error(id)
}

/// Registers the types of the errors; called before the cores start.
pub fn register_types() {
    for class in ErrorClass::ALL {
        let (size, pointers) = class.info();
        TypeInfo::register(class.type_id(), size, pointers);
    }
}

/// A new error, without the fields its class adds and without its stack.
///
/// # Errors
///
/// [`OutOfMemory`] when the heap has no room.
pub fn new_error(class: ErrorClass, code: &str, message: &str) -> Result<NonNull<u8>, OutOfMemory> {
    let object = Heap::try_alloc(class.type_id(), class.info().0 as usize)?;
    // The fields are filled as they are made, each one a new string; the handle keeps the error meanwhile.
    let handle = Heap::root(object);
    let fields = object.cast::<ErrorObject>().as_ptr();
    // SAFETY: a new object of the size of its class, which starts with the common fields.
    unsafe { (*fields).cause = UnknownField::UNDEFINED };
    let texts = [
        (offset_of!(ErrorObject, name), class.name()),
        (offset_of!(ErrorObject, message), message),
        (offset_of!(ErrorObject, code), code),
    ];
    for (field, text) in texts {
        let string = string_object::from_str(text)?;
        // SAFETY: a live error and the offset of one of its fields. A collection of the string may have made the error
        // old, so the store has its barrier; both are in the heap, so it cannot fail.
        unsafe {
            let field = object.cast::<*mut u8>().byte_add(field);
            let _ = rt_gc::generations::write_barrier(object, field.as_ptr().cast_const().cast(), string.as_ptr());
            field.write(string.as_ptr());
        }
    }
    drop(handle);
    Ok(object)
}

/// The `SuppressedError` of the end of a `using`: `error`, which the disposal threw, and `suppressed`, the one that was
/// leaving the block. It has its stack.
///
/// # Errors
///
/// [`OutOfMemory`] when the heap has no room.
pub fn suppressed_error(error: NonNull<u8>, suppressed: NonNull<u8>) -> Result<NonNull<u8>, OutOfMemory> {
    let handles = [Heap::root(error), Heap::root(suppressed)];
    let made = new_error(ErrorClass::Suppressed, "", SUPPRESSED_MESSAGE)?;
    let fields = made.cast::<*mut u8>();
    let own = SIZE as usize;
    let code = (offset_of!(ErrorObject, code), undefined());
    for (at, value) in [code, (own, error.as_ptr()), (own + 8, suppressed.as_ptr())] {
        // SAFETY: a live error of the class and the offset of one of its fields. All are errors of the heap or
        // immortal ones, so the barrier cannot fail.
        unsafe {
            let field = fields.byte_add(at);
            let _ = rt_gc::generations::write_barrier(made, field.as_ptr().cast_const().cast(), value);
            field.write(value);
        }
    }
    drop(handles);
    // SAFETY: a live error, made here.
    unsafe { crate::trace::record(made) };
    Ok(made)
}

/// The text `toString` gives: the name and the message joined by `": "`, or one of them when the other is empty.
///
/// # Safety
///
/// `error` is a live error.
#[must_use]
pub unsafe fn text(error: NonNull<u8>) -> String {
    let of = |string: *mut u8| {
        let Some(string) = NonNull::new(string) else { return String::new() };
        // SAFETY: the caller's contract; the name and the message of an error are strings.
        String::from_utf8_lossy(unsafe { string_object::bytes(string) }).into_owned()
    };
    // SAFETY: the caller's contract.
    let (name, message) = unsafe {
        let error = error.cast::<ErrorObject>().as_ref();
        (of(error.name), of(error.message))
    };
    let between = if name.is_empty() || message.is_empty() { "" } else { ": " };
    format!("{name}{between}{message}")
}

/// The `RangeError` `ERR_OUT_OF_MEMORY`, the same one every time.
#[must_use]
pub fn out_of_memory() -> NonNull<u8> {
    NonNull::from(&OUT_OF_MEMORY.0).cast()
}
