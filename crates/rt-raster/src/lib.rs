//! Drawing for the social images (068 FR-005): paths, colours and images over a grid of pixels from `tiny-skia`, the
//! outlines of fonts from `ttf-parser`, the places of the letters from `rustybuzz`, and SVG from `resvg`.

#![forbid(unsafe_code)]

mod cast;
pub mod path;
pub mod shape;
pub mod skia;
mod strict_num;
pub mod svg;
pub mod ttf;
