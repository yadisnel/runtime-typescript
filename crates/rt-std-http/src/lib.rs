//! The native part of `rt:http` (033): the server that gives each request to the `fetch` of a program (014).

#![forbid(unsafe_code)]

pub mod address;
pub mod assets;
pub mod authority;
pub mod blocks;
pub mod client;
pub mod compress;
#[cfg(target_os = "linux")]
mod connection;
pub mod date;
pub mod decode;
pub mod error_page;
#[cfg(target_os = "linux")]
pub mod fetch_bridge;
pub mod figures;
pub mod files;
pub mod limits;
pub mod message;
pub mod probes;
#[cfg(target_os = "linux")]
mod record;
pub mod request;
pub mod request_log;
pub mod routing;
pub mod security;
pub mod sender;
pub mod sending;
pub mod stored;
pub mod traffic;
pub mod upload;
mod waits;
pub mod ws;
