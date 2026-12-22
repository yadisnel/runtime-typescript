//! The reader of `.clif` files, `cranelift-reader`: only the tests use it.

pub use error::ParseError;
pub use isaspec::IsaSpec;
pub use parser::{ParseOptions, parse_test};
pub use testcommand::{TestCommand, TestOption};
pub use testfile::{Details, TestFile};

mod error;
mod isaspec;
mod lexer;
mod parser;
mod run_command;
mod sourcemap;
mod testcommand;
mod testfile;
