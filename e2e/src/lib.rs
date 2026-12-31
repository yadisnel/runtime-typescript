//! What the system tests share: the toolchain of this repository installed in a folder, the servers it builds and
//! an HTTP client that shows the bytes of each answer. The gates of the repository install the toolchain too, so that part
//! is there on any machine.

#[cfg(target_os = "linux")]
pub mod browser;
pub mod client;
#[cfg(target_os = "linux")]
pub mod collector;
pub mod figures;
#[cfg(target_os = "linux")]
pub mod front;
#[cfg(target_os = "linux")]
pub mod peer;
#[cfg(target_os = "linux")]
pub mod secured;
#[cfg(target_os = "linux")]
pub mod server;
pub mod toolchain;
pub mod visitor;
