//! The code generators of Cranelift: ISLE, the language of its instruction selection rules, and the descriptions of its
//! instructions, settings and x86-64 encodings. The build script of `rtc-cranelift` calls [`build::generate`].
#![forbid(unsafe_code)]

pub mod assembler;
pub mod build;
pub mod isle;
pub mod meta;
pub mod shared;
pub mod srcgen;
