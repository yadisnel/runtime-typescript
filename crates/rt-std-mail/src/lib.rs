//! The native part of `rt:mail` (050): messages, their signature, the protocol of the servers and their connections (D-027).
#![forbid(unsafe_code)]

pub mod address;
pub mod calls;
pub mod dkim;
mod header;
pub mod mailer;
pub mod mime;
pub mod smtp;
