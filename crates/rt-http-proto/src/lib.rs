//! HTTP without I/O: HTTP/1.1 of a client ([`http1`]) and of a server ([`server1`]), HTTP/2 of a server
//! ([`http2`], with HPACK in [`hpack`]) and of a client ([`http2_client`]), one connection of a server that speaks either ([`server`]),
//! Server-Sent Events ([`sse`]) and the default limits ([`limits`]). The sockets and TLS are the
//! consumer's.
#![forbid(unsafe_code)]
#![cfg_attr(coverage, feature(coverage_attribute))]

mod chunked;
pub mod early;
mod fields;
pub mod hpack;
pub mod http1;
pub mod http2;
pub mod http2_client;
pub mod http2_frames;
pub mod huffman;
mod input;
pub mod limits;
pub mod server;
pub mod server1;
pub mod sse;
