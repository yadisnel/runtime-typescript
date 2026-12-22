//! The diagnostics of the compiler (016): the form every message has, their order, and the terminal, JSON and SARIF
//! renderers. The compiler crates make diagnostics; the command line prints them.

#![forbid(unsafe_code)]

pub mod catalogue;
pub mod diagnostic;
pub mod equivalents;
pub mod examples;
pub mod explain;
pub mod fix;
pub mod json;
pub mod page;
pub mod report;
pub mod sarif;
pub mod source_map;
pub mod terminal;
mod width;

pub use catalogue::Code;
pub use diagnostic::{Diagnostic, Edit, Label, Origin, Severity, Source, Span};
pub use report::Report;
