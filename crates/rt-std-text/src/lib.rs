//! The part of `rt:text` (025) that is native: what needs the tables of Unicode or of HTML. `std/text`
//! declares the functions and calls these.

#![forbid(unsafe_code)]

pub mod html;
pub mod unicode;
