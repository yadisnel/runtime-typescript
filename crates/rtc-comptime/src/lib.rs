//! Compile-time evaluation (015): the calls of `comptime` in a program, what they may take and give, the program that
//! runs them in the build, and their results as constants of the executable.

#![forbid(unsafe_code)]

pub mod build;
pub mod cache;
pub mod check;
pub mod declared;
pub mod embed;
pub mod find;
pub mod serialize;
pub mod trim;
pub mod wire;
pub mod worker;
pub mod world;
