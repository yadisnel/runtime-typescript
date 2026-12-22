//! The read-only data of a module: the images of its constants, which are those of `rt-abi`.

use rt_abi::header::Header;
pub use rt_abi::image::BigIntImage;
use rtc_ir::text::Wtf8;

/// Every constant starts at a multiple of this, as every object does.
pub const ALIGN: u64 = rt_abi::object::OBJECT_ALIGN as u64;

/// The object of a string constant.
///
/// # Errors
///
/// When it is longer than the longest string.
pub fn string(text: &Wtf8) -> Result<Vec<u8>, String> {
    rt_abi::image::string(text.as_bytes()).map_err(|error| error.to_string())
}

/// A `bigint` constant.
///
/// # Errors
///
/// When `digits` is not a number.
pub fn bigint(digits: &str) -> Result<BigIntImage, String> {
    rt_abi::image::bigint(digits).ok_or_else(|| format!("`{digits}` is not a bigint"))
}

/// The bits of the header of an object that no collector manages, without its type id: those of a constant, and of an
/// object in the frame of a function.
#[must_use]
pub fn immortal_header() -> u64 {
    Header::immortal(0).bits()
}
