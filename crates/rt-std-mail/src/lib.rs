//! The native part of `rt:mail` (050): messages, their signature and the protocol of the servers, without sockets (D-027).
#![forbid(unsafe_code)]

pub mod address;
pub mod dkim;
mod header;
pub mod mime;
pub mod smtp;
