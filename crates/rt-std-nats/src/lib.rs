//! The native part of `rt:nats` (037): the client of NATS (D-027). [`calls`] has the operations that
//! `std/nats/` asks for.
//!
//! A [`session::Session`] gives the bytes that it reads to a [`client::Client`] and writes the bytes that this gives.
//! `JetStream` and its buckets are requests and messages over it: [`jetstream`], [`pull`] and [`kv`] make them and read
//! them, and [`consumer`] sends them.
#![forbid(unsafe_code)]

pub mod calls;
pub mod client;
pub mod consumer;
pub mod error;
pub mod jetstream;
pub mod kv;
pub mod nkey;
pub mod proto;
pub mod pull;
pub mod servers;
pub mod session;
