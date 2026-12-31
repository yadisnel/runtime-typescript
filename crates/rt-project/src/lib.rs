//! A project of rt: its manifest, its files, what the compiler and the rules find in it, and the files of a new one. The
//! command line, the language server and the gates of the repository read projects through it.

#![forbid(unsafe_code)]

pub mod analysis;
pub mod assets;
mod beacons;
mod comptime_calls;
pub mod content;
pub mod declarations;
pub mod disk;
mod durations;
mod early;
pub mod fix;
pub mod hosted;
pub mod hot;
mod islands;
pub mod jsonc;
pub mod links;
pub mod linted;
pub mod manifest;
mod messages;
pub mod operations;
pub mod pool;
pub mod project;
pub mod proto_types;
mod request_data;
mod routing;
pub mod rtx;
mod schedules;
pub mod schema;
pub mod seo;
pub mod settings;
mod source_maps;
pub mod sql;
pub mod templates;
mod text_format;
mod text_names;
mod text_template;
mod text_types;
pub mod trace;
pub mod tsconfig;
pub mod types;
mod validated_types;
pub mod worker;
mod written_routes;
pub mod zones;
