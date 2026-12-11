//! The values of compiled programs and the entry points the code generator calls (010). For now it holds the number
//! conversions of 004: the formatting of FR-009 and the parsing of FR-010, over the copy of `teseladb-js` in
//! `rt-jsnum` (D-058).

#![forbid(unsafe_code)]

pub mod num_format;
pub mod num_parse;
pub mod string;
