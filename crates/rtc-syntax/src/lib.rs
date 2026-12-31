//! Parsing of rt source files: SWC in TypeScript mode, its errors mapped to the
//! `syntax::` codes of `contracts/syntax-codes.md`, positions in UTF-16 lines and columns, and the kinds of module an
//! extension names, the imports of a module and JSON modules.

#![forbid(unsafe_code)]

pub mod codes;
pub mod docs;
pub mod ext;
pub mod imports;
pub mod json;
pub mod order;
pub mod parse;
pub mod walk;
pub mod walk_mut;
pub use rtc_diag::source_map;
