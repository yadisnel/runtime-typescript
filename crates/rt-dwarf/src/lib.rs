//! DWARF data for the unwinder and the debugger: the constants, writers and readers of `gimli` 0.34.0.
//! [`write::FrameTable`] builds the call frame information of `.eh_frame` and [`read::EhFrame`] reads it.
//! [`write::DwarfUnit`] builds the debugging information of a module.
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
pub mod read;
pub mod write;
