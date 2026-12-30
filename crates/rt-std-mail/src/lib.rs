//! The native part of `rt:mail`: messages, their signature, the protocol of the servers and their connections.
#![forbid(unsafe_code)]

pub mod address;
pub mod calls;
pub mod dkim;
mod header;
pub mod mailer;
pub mod mime;
pub mod smtp;
