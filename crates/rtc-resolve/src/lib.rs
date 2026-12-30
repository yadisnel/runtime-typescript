//! Module resolution of rt programs (006): the rules of `contracts/resolution.md` turn an import's specifier into a
//! module of the project, the toolchain's `std/` or a dependency, over files the driver reads through
//! [`provider::SourceProvider`]. The crate does no I/O, so its tests run on projects held in memory.

#![forbid(unsafe_code)]

pub mod boundaries;
pub mod codes;
pub mod entries;
pub mod glob;
pub mod graph;
pub mod hash;
pub mod hosted;
pub mod internal;
pub mod npm;
pub mod provider;
pub mod route_tree;
pub mod router;
pub mod routes;
pub mod rules;
mod scopes;
mod specifier;
mod tdz;
