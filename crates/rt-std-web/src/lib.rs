//! The native part of the web standards, which `std/web/` calls: URLs and domain names
//! (014, 021), and the bodies of forms.
#![forbid(unsafe_code)]

pub mod idna;
pub mod multipart;
mod punycode;
pub mod url;
