//! The DNS resolver (D-007).
//!
//! [`Resolver`] has the whole behaviour: the names of the machine, the search list, the order of the servers, the retry over
//! TCP, the chains of aliases and the cache. It asks a [`Transport`] to move each message, so it runs on any system.

mod cache;
pub mod config;
mod error;
pub mod message;
pub mod name;
mod resolver;
mod stream;
#[cfg(target_os = "linux")]
pub mod system;

pub use error::Error;
pub use resolver::{Answer, Family, Resolver, Transport};
pub use stream::ask_by_tcp;
