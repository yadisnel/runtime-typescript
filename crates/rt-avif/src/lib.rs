//! The encoder of AVIF: `rav1e` without its assembly, the choices of `ravif` for still pictures and the file around
//! them. It takes one thread and no clock, so an image always gives the same bytes.

#![deny(unsafe_code)]

mod clean_alpha;
mod container;
mod encoder;
mod rav1e;
mod support;
mod v_frame;

pub use encoder::{BEST_QUALITY, CHANNELS, Error, FASTEST, Options, encode};
