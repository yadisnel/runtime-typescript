//! What the system tests share: the toolchain of this repository installed in a folder, the servers it builds and
//! an HTTP client that shows the bytes of each answer.

#![cfg(target_os = "linux")]

pub mod browser;
pub mod client;
pub mod collector;
pub mod front;
pub mod peer;
pub mod secured;
pub mod server;
pub mod toolchain;
