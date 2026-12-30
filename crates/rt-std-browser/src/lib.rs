//! What `rt test` does for `rt:test/browser` (055 FR-011 to FR-015): it starts the browsers that the processes of the tests
//! ask for, compares their screenshots with the ones that are kept, and writes the traces of the tests that fail. It
//! starts the container of `testServer` too (055 FR-005).
//!
//! The tests drive a browser themselves, through its own protocol (`std/test/browser/`).

#![forbid(unsafe_code)]

pub mod database;
pub mod diff;
pub mod launch;
pub mod screenshots;
pub mod service;
pub mod trace;

/// The script that answers for a page: an expression whose value has the functions that `std/test/browser/` calls.
pub const SCRIPT: &str = concat!(
    "(() => {\n",
    include_str!("page/tree.js"),
    include_str!("page/aria.js"),
    include_str!("page/actions.js"),
    include_str!("page/contrast.js"),
    include_str!("page/rules.js"),
    "})()"
);
