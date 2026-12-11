//! Parsing of rt source files (006): SWC in TypeScript mode, its errors mapped to the
//! `syntax::` codes of `contracts/syntax-codes.md`, positions in UTF-16 lines and columns, and the kinds of module an
//! extension names.

#![forbid(unsafe_code)]

pub mod codes;
pub mod ext;
pub mod parse;
pub mod source_map;
