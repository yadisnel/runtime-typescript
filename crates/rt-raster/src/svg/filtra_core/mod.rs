//! Pixel-level types and algorithms shared by the crates of filtra.
//!
//! This is an internal crate and not meant for external consumption.

pub mod blur;
mod color_space;
mod convolve_matrix;
mod lighting;
mod rect;
mod turbulence;

pub use color_space::ColorSpace;
pub use convolve_matrix::Convolution;
pub use lighting::{Light, Lighting, Reflection};
pub use rect::IntRect;
pub use turbulence::Turbulence;
