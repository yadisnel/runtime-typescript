//! The test corpora of the compiler. `strict/` holds the suite of 003 that `cargo xtask strict-suite` runs: accepted
//! programs with their expected output, rejected programs with their expected diagnostic and rewrite, and `MILESTONE`,
//! the milestone the compiler has reached (`none` before M0). `syntax/` holds the erroneous files of 006, each with the
//! diagnostics it gives in a `.expected` file, which `rtc-syntax`'s `tests/corpus.rs` checks.

#![forbid(unsafe_code)]

/// The folder of the strict suite, from this crate's root.
pub const STRICT_SUITE: &str = "strict";

/// The folder of the syntax corpus of 006, from this crate's root.
pub const SYNTAX_CORPUS: &str = "syntax";

/// The folder of the escape corpus of 008, from this crate's root.
pub const ESCAPE_CORPUS: &str = "analysis/escape-soundness";
