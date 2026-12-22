//! DWARF data for the unwinder and the debugger: the writers and constants of `gimli` 0.34.0. [`write::FrameTable`] builds
//! the call frame information of `.eh_frame`.
#![forbid(unsafe_code)]
#![warn(
    missing_debug_implementations,
    elided_lifetimes_in_paths,
    explicit_outlives_requirements
)]

mod common;
pub use crate::common::*;

mod arch;
pub use crate::arch::*;

pub mod constants;
pub use crate::constants::*;

mod endianity;
pub use crate::endianity::*;

pub mod leb128;
pub mod write;
