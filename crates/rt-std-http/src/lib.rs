//! The native part of `rt:http`: the server that gives each request to the `fetch` of a program.

#![forbid(unsafe_code)]

pub mod accepted;
pub mod accepted_calls;
#[cfg(target_os = "linux")]
mod accepted_link;
pub mod address;
pub mod ahead_calls;
pub mod assets;
pub mod authority;
pub mod blocks;
pub mod client;
pub mod compress;
#[cfg(target_os = "linux")]
mod connection;
pub mod decode;
pub mod dev;
#[cfg(target_os = "linux")]
mod dev_link;
pub mod drain;
#[cfg(target_os = "linux")]
mod elsewhere;
pub mod error_page;
#[cfg(target_os = "linux")]
pub mod fetch_bridge;
pub mod figures;
pub mod files;
pub mod forward;
pub mod health;
pub mod https;
pub mod limits;
pub mod message;
#[cfg(target_os = "linux")]
mod record;
pub mod request;
pub mod request_log;
pub mod routing;
pub mod secure;
pub mod security;
pub mod sender;
pub mod sending;
pub mod servers;
pub mod shell;
pub mod still_calls;
pub mod stills;
pub mod stored;
pub mod target;
pub mod traffic;
pub mod upload;
mod waits;
pub mod ws;

pub use rt_std_net::date;
