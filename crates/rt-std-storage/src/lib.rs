//! The native part of `rt:storage` (051): the buckets of S3 and those of a folder, and the images. The requests of S3,
//! their signature and what a server answers have no sockets (D-027); `remote` sends them.
#![forbid(unsafe_code)]

pub mod answer;
mod buckets;
pub mod calls;
pub mod error;
pub mod image;
pub mod keys;
pub mod local;
pub mod multipart;
mod pool;
pub mod remote;
pub mod s3;
pub mod sending;
pub mod sigv4;
mod web;
mod xml;
