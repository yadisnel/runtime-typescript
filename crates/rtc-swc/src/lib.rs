//! SWC's TypeScript parser and its AST at v1.16.30 (commit `da79677`), with one module per SWC
//! crate and without third-party dependencies.
#![forbid(unsafe_code)]

#[macro_use]
pub mod macros;

#[macro_use]
pub mod atoms;
#[macro_use]
pub mod common;
#[macro_use]
pub mod ast;
#[macro_use]
pub mod parser;
pub mod codegen;
