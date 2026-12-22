//! Object files: the ELF definitions of `object` 0.40.0, its writer of relocatable files, [`write::Object`], and its
//! readers of ELF files and of archives, [`read`].
#![forbid(unsafe_code)]
#![warn(missing_debug_implementations, rust_2018_idioms)]

mod common;
pub use common::*;

mod constants;
pub use constants::*;

pub mod endian;
pub use endian::*;

pub mod pod;

pub mod archive;
pub mod elf;
pub mod read;
pub mod write;
