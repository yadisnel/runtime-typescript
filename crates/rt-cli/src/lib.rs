//! The command-line tool `rt` (040): its commands, the project they work on and the files of a new project.

#![forbid(unsafe_code)]

pub mod analysis;
pub mod args;
pub mod build;
pub mod cmd;
pub mod commands;
pub mod disk;
pub mod jsonc;
pub mod linted;
pub mod lock;
pub mod manifest;
pub mod pool;
pub mod project;
pub mod rtx;
pub mod schema;
pub mod templates;
pub mod toolchain;
pub mod tsconfig;
pub mod watch;
