//! Object files: the ELF definitions of `object` 0.40.0 and its writer of relocatable files, [`write::Object`].
#![forbid(unsafe_code)]
#![warn(missing_debug_implementations, rust_2018_idioms)]

mod common;
pub use common::*;

mod constants;
pub use constants::*;

pub mod endian;
pub use endian::*;

pub mod pod;

pub mod elf;
pub mod write;
