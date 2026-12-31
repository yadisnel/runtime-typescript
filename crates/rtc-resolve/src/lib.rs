//! Module resolution of rt programs: the rules of `contracts/resolution.md` turn an import's specifier into a
//! module of the project, the toolchain's `std/` or a dependency, over files the driver reads through
//! [`provider::SourceProvider`]. The crate does no I/O, so its tests run on projects held in memory.

#![forbid(unsafe_code)]

pub mod assets;
pub mod boundaries;
pub mod codes;
mod covers;
pub mod entries;
mod given;
pub mod glob;
pub mod graph;
pub mod hash;
pub mod hosted;
pub mod intercepts;
pub mod internal;
mod marks;
pub mod npm;
mod pages;
pub mod patterns;
mod pictures;
pub mod provider;
mod refusals;
pub mod route_tree;
pub mod router;
pub mod routes;
pub mod rules;
mod scopes;
pub mod scripts;
pub mod slots;
mod specifier;
pub mod still;
mod still_site;
mod tdz;
pub mod worker;
