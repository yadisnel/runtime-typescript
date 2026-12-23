//! The native part of the web standards, which `std/web/` calls: URLs and domain names (014, 021).
#![forbid(unsafe_code)]

pub mod idna;
mod punycode;
pub mod url;
