//! `rt mcp`: a server of the Model Context Protocol, with which a coding agent checks a project,
//! rewrites it, reads its documentation and builds it.

#![forbid(unsafe_code)]

pub mod docs;
mod functions;
pub mod http;
mod library;
pub mod project;
pub mod prompts;
pub mod resources;
pub mod server;
pub mod shape;
pub mod tools;
