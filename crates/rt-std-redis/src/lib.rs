//! The native part of `rt:redis`: the client of Redis and Valkey. [`calls`] has the operations
//! that `std/redis/` asks for.
//!
//! A connection gives the bytes that it reads to a [`pipeline::Pipeline`] and writes the bytes that this gives.
#![forbid(unsafe_code)]

pub mod answer;
pub mod calls;
pub mod client;
pub mod cluster;
pub mod connection;
pub mod error;
pub mod pipeline;
pub mod resp3;
pub mod sentinel;
pub mod subscriptions;
