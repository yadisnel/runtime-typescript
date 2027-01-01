//! Turns a filter into steps on pixel images, which settle everything that affects the result.
//!
//! Every step writes all pixels of its destination image. Pixels outside of a source image are
//! transparent black.

mod buffers;
mod planner;

pub(crate) use buffers::assign_buffers;
pub(crate) use planner::plan;

use crate::svg::filtra_core::Convolution;
use crate::svg::filtra_core::Lighting;
use crate::svg::filtra_core::Turbulence;
use crate::svg::filtra_core::{ColorSpace, IntRect};
use crate::svg::filtra_types::BlendMode;
use crate::svg::filtra_types::ColorChannel;
use crate::svg::filtra_types::CompositeOperator;
use crate::svg::filtra_types::MorphologyOperator;

/// The steps that evaluate a filter.
#[derive(Debug)]
pub(crate) struct Plan {
    /// The steps in execution order.
    pub(crate) steps: Vec<Step>,
    /// The pixels of each image, indexed by [`ImageId`].
    pub(crate) rects: Vec<IntRect>,
    /// The result in sRGB.
    pub(crate) output: ImageId,
}

/// An operation that computes the result of a primitive.
#[derive(Debug)]
pub(crate) enum Step {
    /// Copies the alpha channel of an image with black color.
    Alpha { src: ImageId, dst: ImageId },
    /// Converts the colors of an image.
    Convert { src: ImageId, dst: ImageId, from: ColorSpace, to: ColorSpace },
    /// Fills with a premultiplied color.
    Flood { dst: ImageId, color: [u8; 4] },
    /// Fills with the image of an `feImage` node, which the caller renders.
    Image {
        dst: ImageId,
        /// The index of the `feImage` node in the filter.
        node: usize,
    },
    /// Moves an image by whole pixels.
    Offset { src: ImageId, dst: ImageId, dx: i64, dy: i64 },
    /// Repeats the `cell` part of an image.
    Tile {
        src: ImageId,
        /// The repeated pixels.
        cell: IntRect,
        dst: ImageId,
    },
    /// Composites `src` onto `backdrop`.
    Composite { src: ImageId, backdrop: ImageId, operator: CompositeOperator, dst: ImageId },
    /// Blends `src` into `backdrop`.
    Blend {
        src: ImageId,
        backdrop: ImageId,
        mode: BlendMode,
        /// Whether the result is composited onto the backdrop with source over.
        composite: bool,
        dst: ImageId,
    },
    /// Stacks images with source over, the first one at the bottom.
    Merge { srcs: Vec<ImageId>, dst: ImageId },
    /// Sets each pixel to the component-wise minimum or maximum of an image over the
    /// `2 rx + 1` by `2 ry + 1` pixels centered on it.
    Morphology { src: ImageId, dst: ImageId, operator: MorphologyOperator, rx: u32, ry: u32 },
    /// Moves the pixels of `src` by the channels of `map`.
    DisplacementMap {
        src: ImageId,
        map: ImageId,
        dst: ImageId,
        /// The horizontal and vertical displacement scale in pixels.
        scale: [f32; 2],
        /// The channels of `map` moving pixels along x and y.
        channels: [ColorChannel; 2],
    },
    /// Fills with Perlin turbulence.
    Turbulence { dst: ImageId, turbulence: Turbulence },
    /// Transforms the unpremultiplied colors of an image with a matrix.
    ColorMatrix {
        src: ImageId,
        dst: ImageId,
        /// A 4×5 matrix in row-major order, applied to `[R, G, B, A, 1]`.
        matrix: [f32; 20],
    },
    /// Remaps the unpremultiplied channels of an image with a function per channel.
    ComponentTransfer {
        src: ImageId,
        dst: ImageId,
        /// The functions of red, green, blue and alpha, as the values at the start and end of
        /// equal regions of `[0, 1]`.
        functions: [Vec<[f32; 2]>; 4],
    },
    /// Sets each pixel to the sum of the pixels of `src` around it, weighted by a matrix.
    ConvolveMatrix { src: ImageId, dst: ImageId, convolution: Convolution },
    /// Lights the alpha of `src` as a height map, sampled at the corner of each pixel with the
    /// smallest user-space coordinates.
    Lighting { src: ImageId, dst: ImageId, lighting: Lighting },
    /// Blurs an image with a Gaussian.
    GaussianBlur {
        src: ImageId,
        dst: ImageId,
        /// The standard deviations along x and y in pixels.
        std_dev: [f32; 2],
    },
}

impl Step {
    /// How many times the step works on each pixel that it writes.
    pub(crate) fn weight(&self) -> u64 {
        /// What an octave of noise costs. The kernel has no more than 24 of them.
        const OCTAVE: u64 = 16;
        const MOST_OCTAVES: u32 = 24;
        match self {
            Self::ConvolveMatrix { convolution, .. } => convolution.weights.len() as u64 + 1,
            Self::Turbulence { turbulence, .. } => u64::from(turbulence.octaves.min(MOST_OCTAVES)) * OCTAVE + 1,
            Self::Merge { srcs, .. } => srcs.len() as u64 + 1,
            Self::Morphology { .. } | Self::Lighting { .. } | Self::GaussianBlur { .. } => 8,
            _ => 2,
        }
    }

    pub(crate) fn reads(&self) -> impl Iterator<Item = ImageId> {
        let (fixed, rest): ([Option<ImageId>; 2], &[ImageId]) = match self {
            Self::Flood { .. } | Self::Image { .. } => ([None, None], &[]),
            Self::Alpha { src, .. } | Self::Convert { src, .. } => ([Some(*src), None], &[]),
            Self::Offset { src, .. } => ([Some(*src), None], &[]),
            Self::Tile { src, .. } => ([Some(*src), None], &[]),
            Self::Composite { src, backdrop, .. } => ([Some(*src), Some(*backdrop)], &[]),
            Self::Blend { src, backdrop, .. } => ([Some(*src), Some(*backdrop)], &[]),
            Self::Merge { srcs, .. } => ([None, None], srcs),
            Self::Morphology { src, .. } => ([Some(*src), None], &[]),
            Self::DisplacementMap { src, map, .. } => ([Some(*src), Some(*map)], &[]),
            Self::Turbulence { .. } => ([None, None], &[]),
            Self::ColorMatrix { src, .. } => ([Some(*src), None], &[]),
            Self::ComponentTransfer { src, .. } => ([Some(*src), None], &[]),
            Self::ConvolveMatrix { src, .. } => ([Some(*src), None], &[]),
            Self::Lighting { src, .. } => ([Some(*src), None], &[]),
            Self::GaussianBlur { src, .. } => ([Some(*src), None], &[]),
        };

        fixed.into_iter().flatten().chain(rest.iter().copied())
    }

    pub(crate) fn writes(&self) -> ImageId {
        match self {
            Self::Alpha { dst, .. } | Self::Convert { dst, .. } | Self::Flood { dst, .. } | Self::Image { dst, .. } => {
                *dst
            }
            Self::Offset { dst, .. } => *dst,
            Self::Tile { dst, .. } => *dst,
            Self::Composite { dst, .. } => *dst,
            Self::Blend { dst, .. } => *dst,
            Self::Merge { dst, .. } => *dst,
            Self::Morphology { dst, .. } => *dst,
            Self::DisplacementMap { dst, .. } => *dst,
            Self::Turbulence { dst, .. } => *dst,
            Self::ColorMatrix { dst, .. } => *dst,
            Self::ComponentTransfer { dst, .. } => *dst,
            Self::ConvolveMatrix { dst, .. } => *dst,
            Self::Lighting { dst, .. } => *dst,
            Self::GaussianBlur { dst, .. } => *dst,
        }
    }
}

/// An image that a step reads or writes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ImageId(pub(crate) usize);
