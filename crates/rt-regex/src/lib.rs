//! The regular expressions of ECMAScript 2025, by backtracking: the engine of `RegExp` (019 FR-011).
//!
//! The text of a match is a `&str`, an ASCII one, or UTF-16. A search of a JavaScript string that is not ASCII is by code
//! units, [`Regex::find_from_ucs2`], and with the flag `u` or `v` by code points, [`Regex::find_from_utf16`]. The places of
//! a match are those of the text that it was given.
//!
//! ```
//! let re = rt_regex::Regex::new(r"(\d{4})-(\d\d)").unwrap();
//! let found = re.find("on 2026-12").unwrap();
//! assert_eq!((found.range(), found.group(1)), (3..10, Some(3..7)));
//! ```
//!
//! # The limit of a search
//!
//! Backtracking can take a time that is exponential in the length of the text. The searches whose name ends in `_budgeted`
//! give up after some steps (056 FR-009). A step is a backtrack, or 64 units of the text that a loop or a backreference
//! reads.

#![forbid(unsafe_code)]

pub use crate::api::*;
pub use crate::redos::backtracks_exponentially;
pub use crate::shape::{Assertion, Shape, shape};
pub use crate::unicode::is_name_character;

#[macro_use]
mod util;

mod api;
mod bytesearch;
mod charclasses;
mod classicalbacktrack;
mod codepointset;
mod cursor;
mod emit;
mod exec;
mod indexing;
mod insn;
mod ir;
mod matchers;
mod optimizer;
mod parse;
mod position;
mod redos;
mod scm;
mod search;
mod shape;
mod startpredicate;
mod types;
mod unicode;
mod unicodetables;
