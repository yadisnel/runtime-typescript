//! What each command does, one file per command.

pub mod agents;
pub mod bench;
pub mod build;
mod build_static;
pub mod check;
mod check_security;
pub mod clean;
pub mod completions;
pub mod debug;
pub mod deps;
pub mod dev;
pub mod doc;
pub mod doctor;
pub mod explain;
pub mod fix;
pub mod fmt;
pub mod font;
pub mod help;
pub mod info;
pub mod jobs;
pub mod lint;
pub mod login;
pub mod lsp;
pub mod mcp;
mod members;
pub mod migrate;
pub mod module;
pub mod new;
pub mod publish;
pub mod rtx;
pub mod run;
mod session;
pub mod sql;
mod sql_server;
pub mod test;
pub mod tls;
pub mod tree;
pub mod unpack;
pub mod upgrade;
pub mod version;

use rt_project::project::{Project, ProjectError};

use crate::args::Invocation;

/// The project of a command: the one of `--manifest-path`, or the nearest from the folder it runs in up.
///
/// # Errors
///
/// When there is no manifest or it is wrong.
pub fn project(invocation: &Invocation) -> Result<Project, ProjectError> {
    Project::find(invocation.folder(), invocation.value("--manifest-path"))
}
