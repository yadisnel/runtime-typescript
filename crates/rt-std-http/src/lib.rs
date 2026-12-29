//! The native part of `rt:http` (033): the server that gives each request to the `fetch` of a program (014).

#![forbid(unsafe_code)]

pub mod address;
pub mod assets;
pub mod authority;
pub mod client;
#[cfg(target_os = "linux")]
mod connection;
pub mod date;
pub mod dev;
#[cfg(target_os = "linux")]
mod dev_link;
pub mod drain;
pub mod error_page;
#[cfg(target_os = "linux")]
pub mod fetch_bridge;
pub mod health;
pub mod limits;
pub mod message;
pub mod request;
pub mod routing;
pub mod security;
pub mod sender;
pub mod stored;
pub mod ws;
