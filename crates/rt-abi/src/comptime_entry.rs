//! What `rt:comptime` reads (015 `contracts/api-rt-comptime.md`): the worker of the build says how, and any other program
//! has nothing to read with.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::io;
use std::ptr::NonNull;
use std::sync::OnceLock;

use rt_std_encoding::base64;

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::string_object::{self, bytes};
use crate::unwind::throwing;

/// The code of a read outside `comptime`.
const ERR_NOT_COMPTIME: &str = "ERR_NOT_COMPTIME";

/// What is read of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The text of a file.
    Text,
    /// The names in a folder, with a `/` between them.
    Names,
    /// The bytes of a file, which the string has in base64.
    Bytes,
}

/// Gives what is at a path.
pub type Reader = fn(&str, Form) -> io::Result<Vec<u8>>;

static READER: OnceLock<Reader> = OnceLock::new();

/// Sets how `rt:comptime` reads, in the worker of a build.
///
/// # Panics
///
/// When it is set already.
pub fn set_comptime_read(reader: Reader) {
    assert!(READER.set(reader).is_ok(), "the reader of `comptime` is set twice");
}

/// The error of a path that cannot be read, with its POSIX name.
fn unread(path: &str, failure: &io::Error) -> NonNull<u8> {
    let code = match failure.kind() {
        io::ErrorKind::NotFound => "ENOENT",
        io::ErrorKind::IsADirectory => "EISDIR",
        io::ErrorKind::NotADirectory => "ENOTDIR",
        _ => "EIO",
    };
    error(ErrorClass::Error, code, &format!("cannot read `{path}`: {code}"))
}

unsafe extern "C" fn read(path: *mut u8, form: i32, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_comptime_read`.
    let path = String::from_utf8_lossy(unsafe { bytes(object(path)) }).into_owned();
    let Some(reader) = READER.get() else {
        let message = "`rt:comptime` reads files only while a call of `comptime` runs in the build";
        return or_throw(Err(()), |()| error(ErrorClass::Error, ERR_NOT_COMPTIME, message));
    };
    let form = match form {
        0 => Form::Text,
        1 => Form::Names,
        _ => Form::Bytes,
    };
    let given = match reader(&path, form) {
        Ok(given) if form == Form::Bytes => base64::encode(&given, false, true),
        Ok(given) => given,
        Err(failure) => return or_throw(Err(failure), |failure| unread(&path, &failure)),
    };
    or_throw(string_object::from_utf8(&given, region(to)), string_error)
}

throwing! {
    /// What is at `path`: the text of a file when `form` is 0, the names in a folder with a `/` between them when it is 1,
    /// and the bytes of a file in base64 when it is 2.
    fn rt_comptime_read(path: *mut u8, form: i32, region: u8) -> *mut u8 = read;
}

/// The functions of this module.
pub(crate) fn comptime_entry_points() -> [EntryPoint; 1] {
    named![rt_comptime_read]
}
