//! `rt lsp`: a server of the Language Server Protocol 3.17 over the compiler of the project.

#![forbid(unsafe_code)]

pub mod calls;
pub mod exports;
pub mod handlers;
pub mod language;
pub mod links;
pub mod members;
pub mod message;
pub mod names;
pub mod notes;
pub mod outline;
pub mod overlay;
pub mod server;
pub mod types;
pub mod uri;
pub mod written;
