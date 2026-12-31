//! The native part of `rt:net`. [`calls`] has the operations that `std/net/` asks for.
#![forbid(unsafe_code)]

pub mod acme;
#[cfg(target_os = "linux")]
mod address;
mod asks;
pub mod calls;
pub mod connect;
mod datagrams;
pub mod date;
pub mod dns;
mod error;
pub mod link;
mod names;
mod secured;
mod socket;
mod streams;
pub mod tls;
pub mod wait;

pub use error::NetError;
pub use names::configure;
pub use secured::{client_options, server_config};
pub use tls::options::{ClientOptions, Staples, allow_unchecked};
