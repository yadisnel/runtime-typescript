//! The stages of a build: from a checked program to the objects that the linker takes. The cache is asked before a
//! module is compiled.

#![forbid(unsafe_code)]

pub mod locales;
pub mod stages;
pub mod timings;
mod workers;
pub mod zones;

pub use stages::{BuildError, Built, Driver, Lowered, PageRoute, Shared, functions};
pub use timings::{ModuleTime, Stage, Timings};
