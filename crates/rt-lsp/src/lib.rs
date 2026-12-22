//! `rt lsp` (064): a server of the Language Server Protocol 3.17 over the compiler of the project.

#![forbid(unsafe_code)]

pub mod message;
pub mod overlay;
pub mod server;
pub mod uri;
