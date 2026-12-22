//! The native part of `rt:redis` (037): the protocol of Redis and Valkey, without sockets (D-027).
//!
//! A core gives the bytes that it reads to a [`pipeline::Pipeline`] and writes the bytes that this gives.
#![forbid(unsafe_code)]

pub mod cluster;
pub mod pipeline;
pub mod resp3;
pub mod sentinel;
