//! Networking: the socket API and the POSIX stack over kernel sockets.
//!
//! - [`api`] and [`stack`] define the public handles (connected sockets, listeners, datagram
//!   channels, interfaces) and the [`NetworkStack`](api::NetworkStack) each shard owns.
//! - [`posix_stack`] implements them over non-blocking kernel sockets.
//! - [`fd_passing`] sends descriptors to another process over a Unix socket.
//! - [`inet_address`], [`socket_address`], [`socket_defs`] and the wire address types give
//!   the address model.
//!
//! Every object belongs to the shard that created it; moving data between shards goes
//! through explicit cross-shard submission.

pub mod api;
pub mod byteorder;
pub mod config;
pub mod const_;
pub mod fd_passing;
pub mod hash;
pub mod inet_address;
pub mod ipv4_address;
pub mod ipv6_address;
pub mod node_ptr;
pub mod packet;
pub mod packet_data_source;
pub mod posix_stack;
pub mod socket_address;
pub mod socket_defs;
pub mod stack;
pub mod unix_address;
