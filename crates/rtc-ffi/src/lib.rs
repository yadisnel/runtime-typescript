//! The TypeScript side of the native code that a program imports (060): what a crate exports, read from the records that
//! `rt::export` writes, and the module that a program imports as `crate:<name>`.
#![forbid(unsafe_code)]

pub mod decl;
pub mod module;
pub mod records;
pub mod statics;
mod tree;
pub mod types;
