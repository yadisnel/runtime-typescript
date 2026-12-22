//! The last phase of a build (013): from the objects of the program to the files of `dist/`.
//!
//! [`inputs`] lists what the link reads, in its order; [`manifest`] and [`sbom`] describe the build; [`dist`] writes the
//! result. Everything here is a function of its inputs, with no date and no path of the machine, so that the same build
//! gives the same bytes anywhere (FR-010).

#![forbid(unsafe_code)]

pub mod dist;
pub mod inputs;
pub mod link;
pub mod manifest;
pub mod sbom;
pub mod sections;

/// Bytes in lower-case hexadecimal.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
        // Writing to a string cannot fail.
        let _ = write!(out, "{byte:02x}");
        out
    })
}
