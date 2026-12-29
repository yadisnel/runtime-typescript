//! The native part of `rt:storage` (051): the requests of S3, their signature and what a server answers, without sockets
//! (D-027), and the images.
#![forbid(unsafe_code)]

pub mod answer;
pub mod calls;
pub mod image;
pub mod multipart;
pub mod s3;
pub mod sigv4;
mod xml;
