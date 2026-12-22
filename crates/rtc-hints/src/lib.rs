//! What the compiler adds to a diagnostic besides the error (016): the rewrites a machine can apply. They look at the
//! syntax of a module after its check, so the checks that find the errors do not know them.

#![forbid(unsafe_code)]

pub mod rewrites;
mod vars;
