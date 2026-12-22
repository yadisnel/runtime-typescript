//! What the compiler adds to a diagnostic besides the error (016): the rewrites a machine can apply, and the constructs
//! of other frameworks. They look at the syntax of a module, so the checks that find the errors do not know them.

#![forbid(unsafe_code)]

pub mod habits;
pub mod rewrites;
mod vars;
