// Copyright 2017 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

/*!
[resvg](https://github.com/linebender/resvg) is an SVG rendering library.
*/

#![allow(clippy::field_reassign_with_default)]
#![allow(clippy::identity_op)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::uninlined_format_args)]
#![allow(clippy::upper_case_acronyms)]
#![allow(clippy::wrong_self_convention)]

mod budget;
mod clip;
mod filter;
mod geom;
mod image;
mod mask;
mod path;
mod render;

/// Renders a tree onto the pixmap.
///
/// `transform` will be used as a root transform.
/// Can be used to position SVG inside the `pixmap`.
///
/// The produced content is in the sRGB color space.
///
/// Returns `None` when the tree asks for more pixels than a drawing may paint: `pixmap` has then a part of it.
pub fn render(
    tree: &crate::svg::usvg::Tree,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) -> Option<()> {
    let budget = budget::Budget::new(pixmap.width(), pixmap.height());
    render_within(tree, transform, pixmap, &budget);
    (!budget.is_spent()).then_some(())
}

/// Renders a tree, which may be inside another, with the `budget` that is left.
fn render_within(
    tree: &crate::svg::usvg::Tree,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
    budget: &budget::Budget,
) {
    let max_bbox = max_filter_bbox(pixmap.width(), pixmap.height());

    let ctx = render::Context {
        max_bbox,
        needed_bbox: crate::skia::IntRect::from_xywh(0, 0, pixmap.width(), pixmap.height()).unwrap(),
        budget,
    };
    render::render_nodes(tree.root(), &ctx, transform, pixmap);
}

/// Renders a node onto the pixmap.
///
/// `transform` will be used as a root transform.
/// Can be used to position SVG inside the `pixmap`.
///
/// The expected pixmap size can be retrieved from `rt_raster::svg::usvg::Node::abs_layer_bounding_box()`.
///
/// Returns `None` when `node` has a zero size, or asks for more pixels than a drawing may paint.
///
/// The produced content is in the sRGB color space.
pub fn render_node(
    node: &crate::svg::usvg::Node,
    mut transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) -> Option<()> {
    let bbox = node.abs_layer_bounding_box()?;

    let max_bbox = max_filter_bbox(pixmap.width(), pixmap.height());

    transform = transform.pre_translate(-bbox.x(), -bbox.y());

    let budget = budget::Budget::new(pixmap.width(), pixmap.height());
    let ctx = render::Context {
        max_bbox,
        needed_bbox: crate::skia::IntRect::from_xywh(0, 0, pixmap.width(), pixmap.height()).unwrap(),
        budget: &budget,
    };
    render::render_node(node, &ctx, transform, pixmap);

    (!budget.is_spent()).then_some(())
}

pub(crate) trait OptionLog {
    fn log_none<F: FnOnce()>(self, f: F) -> Self;
}

impl<T> OptionLog for Option<T> {
    #[inline]
    fn log_none<F: FnOnce()>(self, f: F) -> Self {
        self.or_else(|| {
            f();
            None
        })
    }
}

fn max_filter_bbox(width: u32, height: u32) -> crate::skia::IntRect {
    crate::skia::IntRect::from_xywh(
        i32::try_from(width).unwrap_or(i32::MAX).saturating_mul(-2),
        i32::try_from(height).unwrap_or(i32::MAX).saturating_mul(-2),
        width.saturating_mul(5),
        height.saturating_mul(5),
    )
    .unwrap_or_else(|| crate::skia::IntRect::from_ltrb(i32::MIN / 2, i32::MIN / 2, i32::MAX / 2, i32::MAX / 2).unwrap())
}

#[cfg(test)]
mod tests {
    #[test]
    fn max_filter_bbox_is_clamped() {
        let bbox = super::max_filter_bbox(u32::MAX, u32::MAX);
        assert_eq!(bbox.left(), i32::MIN / 2);
        assert_eq!(bbox.top(), i32::MIN / 2);
        assert_eq!(bbox.right(), i32::MAX / 2);
        assert_eq!(bbox.bottom(), i32::MAX / 2);
    }
}
