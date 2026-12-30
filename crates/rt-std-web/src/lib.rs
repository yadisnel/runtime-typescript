//! The native part of the web standards, which `std/web/` calls: URLs and domain names
//! (014, 021), the bodies of forms, the encodings of texts and the compressed streams.
#![forbid(unsafe_code)]

pub mod compress;
pub mod encoding;
pub mod forgiving;
pub mod idna;
pub mod multipart;
mod punycode;
pub mod url;
pub mod url_pattern;
