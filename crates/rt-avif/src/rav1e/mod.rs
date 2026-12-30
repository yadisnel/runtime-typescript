//! `rav1e` 0.8.0: the encoder of AV1, with its code in Rust alone and one thread.
#![expect(unsafe_code, reason = "the regions of a frame that the tiles share, in the only module that may have it")]

mod transform;
#[macro_use]
mod cpu_features;

mod activity;
mod dist;
mod ec;
mod partition;
mod predict;
mod quantize;
mod rdo;
mod rdo_tables;
#[macro_use]
mod util;
mod cdef;
pub mod context;
mod deblock;
mod encoder;
mod entropymode;
mod levels;
mod lrf;
mod mc;
mod me;
mod rate;
mod recon_intra;
mod scan_order;
mod segmentation;
pub mod tiling;
mod token_cdfs;

mod api;
mod frame;
mod header;

use api::color;
use encoder::*;
use util::Pixel;

/// What the encoder of images needs.
pub mod prelude {
    pub use super::api::*;
    pub use super::encoder::Tune;
    pub use super::frame::Frame;
    pub use super::partition::BlockSize;
}
