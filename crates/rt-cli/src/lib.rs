//! The command-line tool `rt`: its commands and what they print.

#![forbid(unsafe_code)]

pub mod analyze;
pub mod args;
mod assets;
pub mod bill;
pub mod build;
pub mod cmd;
pub mod commands;
mod compiled;
pub mod comptime;
pub mod config_file;
pub mod crates;
pub mod dev;
pub mod record;
pub mod release;
pub mod sandbox;
pub mod stills;
pub mod toolchain;
pub mod watch;
pub mod worker;
