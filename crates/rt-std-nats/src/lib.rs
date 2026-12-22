//! The native part of `rt:nats` (037): the protocol of NATS, without sockets (D-027).
//!
//! A core gives the bytes that it reads to a [`client::Client`] and writes the bytes that this gives. `JetStream` and its
//! buckets are requests and messages over that client: [`jetstream`], [`pull`] and [`kv`] make them and read them.
#![forbid(unsafe_code)]

pub mod client;
pub mod jetstream;
pub mod kv;
pub mod nkey;
pub mod proto;
pub mod pull;
pub mod servers;
