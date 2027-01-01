//! How much a drawing may paint.

use std::cell::Cell;

use crate::skia::{Point, Rect, Transform};
use crate::svg::usvg::{Path, Stroke};

/// The pixels that a drawing may still paint, each as many times as it is painted.
///
/// A layer, a mask or the tile of a pattern has pixels of its own, and a drawing of some kilobytes may have thousands
/// of them, each as large as the image.
pub(crate) struct Budget(Cell<u64>);

impl Budget {
    /// Enough for a small image with large tiles or pictures inside.
    const LEAST: u64 = 1 << 26;
    /// How many times each pixel of the image may be painted.
    const PER_PIXEL: u64 = 256;
    /// The most for the pixels of an image, which it reaches with four million of them.
    const MOST: u64 = 1 << 30;
    /// A layer is made, painted, masked and put over what is under it.
    const LAYER: u64 = 4;
    /// What a point of a path costs, without the rows of its edge.
    const POINT: u64 = 16;
    /// What an edge costs in each row of pixels, which has four lines of its own.
    const ROW: u64 = 8;
    /// What a dash costs: its two ends, and the outline around them.
    const DASH: u64 = 64;
    /// What a curve of the outline of a stroke costs, for both sides.
    const PART: u64 = 64;
    /// The stroke makes no more of them for a curve of the path.
    const MOST_PARTS: f32 = 4096.0;
    /// A path with more dashes than these is painted without them.
    const MOST_DASHES: f32 = 1_000_000.0;

    pub(crate) fn new(width: u32, height: u32) -> Self {
        let own = area(width, height).saturating_mul(Self::PER_PIXEL).min(Self::MOST);
        Self(Cell::new(Self::LEAST + own))
    }

    /// Counts `amount`. Once there is no more, nothing else is painted.
    pub(crate) fn spend(&self, amount: u64) -> Option<()> {
        let left = self.0.get().checked_sub(amount);
        self.0.set(left.unwrap_or(0));
        left.map(drop)
    }

    /// Counts a layer of `width` by `height` pixels. It goes before the memory of the layer.
    pub(crate) fn spend_layer(&self, width: u32, height: u32) -> Option<()> {
        self.spend(area(width, height).saturating_mul(Self::LAYER))
    }

    /// Counts the fill of `path`, or its `stroke`, over an image of `width` by `height` pixels.
    pub(crate) fn spend_path(
        &self,
        path: &Path,
        stroke: Option<&Stroke>,
        transform: Transform,
        (width, height): (u32, u32),
    ) -> Option<()> {
        if self.is_spent() {
            return None;
        }
        let bounds = path.stroke_bounding_box().and_then(|bounds| bounds.transform(transform));
        let painted = bounds.map_or_else(|| area(width, height), |bounds| visible(bounds, width, height));
        let points = (path.data().points().len() as u64).saturating_mul(Self::POINT);
        let dashes = stroke.map_or(0, |stroke| dashes(path, stroke)).saturating_mul(Self::DASH);
        let parts = stroke.map_or(0, |stroke| parts(path, stroke, transform)).saturating_mul(Self::PART);
        let rows = rows(path, stroke, transform, height).saturating_mul(Self::ROW);
        let outline = points.saturating_add(dashes).saturating_add(parts).saturating_add(rows);
        self.spend(painted.saturating_mul(2).saturating_add(outline).saturating_add(1))
    }

    pub(crate) fn is_spent(&self) -> bool {
        self.0.get() == 0
    }
}

pub(crate) fn area(width: u32, height: u32) -> u64 {
    u64::from(width) * u64::from(height)
}

/// How many pixels of an image are inside `bounds`.
fn visible(bounds: Rect, width: u32, height: u32) -> u64 {
    let across = bounds.right().min(width as f32) - bounds.left().max(0.0);
    let down = bounds.bottom().min(height as f32) - bounds.top().max(0.0);
    if across <= 0.0 || down <= 0.0 {
        return 0;
    }
    (across.ceil() as u64).saturating_mul(down.ceil() as u64)
}

/// The dashes of `stroke` along `path`, by the length of the lines between its points: no curve is longer than those.
fn dashes(path: &Path, stroke: &Stroke) -> u64 {
    let Some(array) = stroke.dasharray() else {
        return 0;
    };
    let length: f32 = path.data().points().windows(2).map(|ends| ends[0].distance(ends[1])).sum();
    let count = length / array.iter().sum::<f32>() * (array.len() / 2) as f32;
    count.min(Budget::MOST_DASHES) as u64
}

/// The rows of an image of `height` pixels that the edges of `path`, or of its `stroke`, go through, all together.
fn rows(path: &Path, stroke: Option<&Stroke>, transform: Transform, height: u32) -> u64 {
    let height = height as f32;
    let row = |mut point: Point| {
        transform.map_point(&mut point);
        point.y.max(0.0).min(height)
    };
    let of_path: f32 = path.data().points().windows(2).map(|ends| (row(ends[0]) - row(ends[1])).abs()).sum();
    let Some(stroke) = stroke else {
        return of_path as u64;
    };
    // The outline goes along both sides, and each dash has two ends as long as the stroke is wide.
    let (across, down) = transform.get_scale();
    let end = (stroke.width().get() * across.max(down)).min(height);
    of_path as u64 * 2 + (end * 2.0) as u64 * dashes(path, stroke)
}

/// The curves of the outline of `stroke` along `path`. A curve is divided until it is a quarter of a pixel from the
/// exact one, and the error of a part goes with the cube of its length.
fn parts(path: &Path, stroke: &Stroke, transform: Transform) -> u64 {
    let (across, down) = transform.get_scale();
    let scale = across.max(down);
    let width = stroke.width().get();
    let parts = |length: f32| ((length + width) * scale * 4.0).cbrt().clamp(1.0, Budget::MOST_PARTS);
    let of_path: f32 = path.data().points().windows(2).map(|ends| parts(ends[0].distance(ends[1]))).sum();
    // A dash is as long as its part of the line, which is not more than all of them.
    let of_dashes = stroke.dasharray().map_or(0.0, |array| parts(array.iter().sum()) * dashes(path, stroke) as f32);
    of_path as u64 + of_dashes as u64
}
