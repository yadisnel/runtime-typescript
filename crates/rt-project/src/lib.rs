//! A project of rt: its manifest, its files, what the compiler and the rules find in it, and the files of a new one. The
//! command line (040), the language server (064) and the gates of the repository read projects through it.

#![forbid(unsafe_code)]

pub mod analysis;
mod comptime_calls;
pub mod disk;
pub mod fix;
pub mod jsonc;
pub mod linted;
pub mod manifest;
pub mod pool;
pub mod project;
pub mod rtx;
pub mod schema;
pub mod templates;
mod text_format;
mod text_names;
mod text_template;
pub mod tsconfig;
mod validated_types;
