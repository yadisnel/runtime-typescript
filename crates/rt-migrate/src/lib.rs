//! `rt migrate` (`contracts/migration.md`): the project of another framework as a project of rt. What cannot
//! be converted stays as it was, where `rt check` gives a `habit::` diagnostic, and the report says why.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

mod data;
mod edits;
pub mod express;
pub mod next;
mod packages;
mod place;
mod react;
pub mod remix;
pub mod report;
mod source;
mod tidy;

pub use report::Report;

/// A file of a project, by its path from the root, with `/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Where it is.
    pub path: String,
    /// What it has.
    pub text: String,
}

/// A project converted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Migrated {
    /// The files of the new project, in the order of their paths.
    pub files: Vec<File>,
    /// The port that the server listened on, when the program had it written.
    pub port: Option<u16>,
    /// The address of the database for `rt.toml`, when the program had it written.
    pub database: Option<String>,
    /// The files that are not code and that the program imports, from the old project to the new one.
    pub copies: BTreeMap<String, String>,
    /// What was converted and what is left.
    pub report: Report,
}
