//! Filter effect kernels on premultiplied RGBA8 pixmaps.
//!
//! This crate provides SIMD-accelerated CPU kernels for each filter primitive defined in
//! [Filter Effects Module Level 1](https://drafts.fxtf.org/filter-effects-1/).
//!
//! Kernels work in a single coordinate space, in which every input is placed with
//! [`Source::new`] and the output with [`Target::new`]. A kernel writes every pixel of its target;
//! pixels outside of an input are transparent black.
//!
//! On WebAssembly, the kernels only use SIMD when compiled with the `simd128` target feature, for
//! example with `RUSTFLAGS="-C target-feature=+simd128"`.
//!
//! # Features
//!
//! Each filter primitive that has a kernel has a feature of the same name in kebab case, such as
//! `gaussian-blur`. `all`, the default, enables every kernel, and `css-functions` enables the ones
//! that filter functions need.

mod alpha;
mod arithmetic;
mod blend;
mod blur;
mod color_matrix;
mod color_space;
mod component_transfer;
mod composite;
mod convolve_matrix;
mod displacement_map;
mod flood;
mod lighting;
mod merge;
mod morphology;
mod mul_q15;
mod offset;
// Some of the shared helpers go unused when only some primitives are enabled.
mod pixmap;
mod simd;
mod tile;
mod turbulence;

pub use alpha::alpha;
pub use blend::blend;
pub use blur::gaussian_blur;
pub use color_matrix::color_matrix;
pub use color_space::convert;
pub use component_transfer::component_transfer;
pub use composite::composite;
pub use convolve_matrix::convolve_matrix;
pub use displacement_map::displacement_map;
pub use flood::flood;
pub use lighting::lighting;
pub use merge::merge;
pub use morphology::morphology;
pub use offset::offset;
pub use pixmap::{Source, Target};
pub use tile::tile;
pub use turbulence::turbulence;

pub use crate::svg::filtra_core::Convolution;
pub use crate::svg::filtra_core::Turbulence;
pub use crate::svg::filtra_core::{ColorSpace, IntRect};
pub use crate::svg::filtra_core::{Light, Lighting, Reflection};
pub use crate::svg::filtra_types as types;
