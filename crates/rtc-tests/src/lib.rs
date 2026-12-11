//! The test corpora of the compiler. `strict/` holds the suite of 003 that `cargo xtask strict-suite` runs: accepted
//! programs with their expected output, rejected programs with their expected diagnostic and rewrite, and `MILESTONE`,
//! the milestone the compiler has reached (`none` before M0).

#![forbid(unsafe_code)]

/// The folder of the strict suite, from this crate's root.
pub const STRICT_SUITE: &str = "strict";
