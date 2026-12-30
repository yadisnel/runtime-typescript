//! SVG over pixels: `usvg` reads a drawing and `resvg` paints it, with the crates that they need. The text inside a
//! drawing is not painted, because it has no fonts to look in.

mod bytes;
pub mod curves;
mod data_url;
pub mod filtra;
pub mod filtra_core;
pub mod filtra_kernels;
pub mod filtra_types;
mod image_size;
mod lanes;
mod log;
pub mod resvg;
pub mod roxmltree;
pub mod simplecss;
pub mod svgtypes;
pub mod usvg;
