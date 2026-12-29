//! The part of `rt:text` (025) that is native: what needs the tables of Unicode or of HTML, which
//! `std/text` calls, and the reader of the templates that the compiler checks.

#![forbid(unsafe_code)]

pub mod dfa;
pub mod format;
pub mod html;
pub mod message;
pub mod regex;
pub mod template;
pub mod unicode;
