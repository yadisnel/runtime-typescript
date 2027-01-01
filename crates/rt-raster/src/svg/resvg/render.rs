// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::svg::resvg::OptionLog;
use crate::svg::resvg::budget::Budget;

pub(crate) struct Context<'a> {
    pub(crate) max_bbox: crate::skia::IntRect,
    /// The part of the target pixmap that contributes to the final image.
    pub(crate) needed_bbox: crate::skia::IntRect,
    /// What may still be painted.
    pub(crate) budget: &'a Budget,
}

pub(crate) fn render_nodes(
    parent: &crate::svg::usvg::Group,
    ctx: &Context,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) {
    for node in parent.children() {
        render_node(node, ctx, transform, pixmap);
    }
}

pub(crate) fn render_node(
    node: &crate::svg::usvg::Node,
    ctx: &Context,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) {
    if ctx.budget.spend(1).is_none() {
        return;
    }

    match node {
        crate::svg::usvg::Node::Group(group) => {
            render_group(group, ctx, transform, pixmap);
        }
        crate::svg::usvg::Node::Path(path) => {
            crate::svg::resvg::path::render(path, crate::skia::BlendMode::SourceOver, ctx, transform, pixmap);
        }
        crate::svg::usvg::Node::Image(image) => {
            crate::svg::resvg::image::render(image, transform, pixmap, ctx.budget);
        }
        crate::svg::usvg::Node::Text(text) => {
            render_group(text.flattened(), ctx, transform, pixmap);
        }
    }
}

fn render_group(
    group: &crate::svg::usvg::Group,
    ctx: &Context,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) -> Option<()> {
    let transform = transform.pre_concat(group.transform());

    if !group.should_isolate() {
        render_nodes(group, ctx, transform, pixmap);
        return Some(());
    }

    let rest = if group.filters().is_empty() {
        crate::skia::Transform::identity()
    } else {
        let sx = transform.sx.hypot(transform.ky);
        let sy = transform.kx.hypot(transform.sy);
        crate::skia::Transform::from_row(
            transform.sx / sx,
            transform.ky / sx,
            transform.kx / sy,
            transform.sy / sy,
            0.0,
            0.0,
        )
    };
    let inv_rest = rest.invert()?;

    let layer_ctx = Context {
        max_bbox: ctx.max_bbox.to_rect().transform(inv_rest)?.round_out()?,
        needed_bbox: ctx.needed_bbox.to_rect().transform(inv_rest)?.round_out()?,
        budget: ctx.budget,
    };
    let (layer, ibbox) = render_layer(group, &layer_ctx, inv_rest.pre_concat(transform))?;

    let paint = crate::skia::Paint {
        shader: crate::skia::Pattern::new(
            layer.as_ref(),
            crate::skia::SpreadMode::Pad,
            crate::skia::FilterQuality::Bilinear,
            group.opacity().get(),
            crate::skia::Transform::from_translate(ibbox.x() as f32, ibbox.y() as f32),
        ),
        blend_mode: convert_blend_mode(group.blend_mode()),
        anti_alias: true,
        ..crate::skia::Paint::default()
    };
    let path = crate::skia::PathBuilder::from_rect(ibbox.to_rect());
    pixmap.fill_path(&path, &paint, crate::skia::FillRule::Winding, rest, None);

    Some(())
}

/// Renders an isolated group into a new layer, returning it and its position.
fn render_layer(
    group: &crate::svg::usvg::Group,
    ctx: &Context,
    transform: crate::skia::Transform,
) -> Option<(crate::skia::Pixmap, crate::skia::IntRect)> {
    let bbox = group.layer_bounding_box()?.transform(transform)?;

    let mut ibbox = if group.filters().is_empty() {
        // Convert group bbox into an integer one, expanding each side outwards by 2px
        // to make sure that anti-aliased pixels would not be clipped.
        crate::skia::IntRect::from_xywh(
            (bbox.x().floor() as i32).checked_sub(2)?,
            (bbox.y().floor() as i32).checked_sub(2)?,
            (bbox.width().ceil() as u32).checked_add(4)?,
            (bbox.height().ceil() as u32).checked_add(4)?,
        )?
    } else {
        // The bounding box for groups with filters is special and should not be expanded by 2px,
        // because it's already acting as a clipping region.
        // Make sure our filter region is not bigger than 5x the canvas size.
        // This is required mainly to prevent huge filter regions that would tank the performance.
        // It should not affect the final result in any way.
        crate::svg::resvg::geom::fit_to_rect(bbox.to_rect().round_out()?, ctx.max_bbox)?
    };

    // Without filters, every pixel of the layer only affects the same pixel of the target,
    // so the parts that don't contribute to the final image can be skipped.
    if group.filters().is_empty() {
        ibbox = crate::svg::resvg::geom::fit_to_rect(ibbox, ctx.needed_bbox)?;
    }

    let shift_ts = {
        // Original shift.
        let mut dx = bbox.x();
        let mut dy = bbox.y();

        // Account for subpixel positioned layers.
        dx -= bbox.x() - ibbox.x() as f32;
        dy -= bbox.y() - ibbox.y() as f32;

        crate::skia::Transform::from_translate(-dx, -dy)
    };

    let transform = shift_ts.pre_concat(transform);
    let ctx = &Context {
        max_bbox: ctx.max_bbox.translate(-ibbox.x(), -ibbox.y())?,
        needed_bbox: crate::skia::IntRect::from_xywh(0, 0, ibbox.width(), ibbox.height())?,
        budget: ctx.budget,
    };

    ctx.budget.spend_layer(ibbox.width(), ibbox.height())?;

    let mut sub_pixmap = crate::skia::Pixmap::new(ibbox.width(), ibbox.height())
        .log_none(|| crate::svg::log::warn!("Failed to allocate a group layer for: {:?}.", ibbox))?;

    render_nodes(group, ctx, transform, &mut sub_pixmap.as_mut());

    if !group.filters().is_empty() {
        for filter in group.filters() {
            crate::svg::resvg::filter::apply(filter, transform, &mut sub_pixmap, ctx.budget)?;
        }
    }

    if let Some(clip_path) = group.clip_path() {
        crate::svg::resvg::clip::apply(clip_path, transform, &mut sub_pixmap, ctx.budget)?;
    }

    if let Some(mask) = group.mask() {
        crate::svg::resvg::mask::apply(mask, ctx, transform, &mut sub_pixmap)?;
    }

    Some((sub_pixmap, ibbox))
}

fn convert_blend_mode(mode: crate::svg::usvg::BlendMode) -> crate::skia::BlendMode {
    match mode {
        crate::svg::usvg::BlendMode::Normal => crate::skia::BlendMode::SourceOver,
        crate::svg::usvg::BlendMode::Multiply => crate::skia::BlendMode::Multiply,
        crate::svg::usvg::BlendMode::Screen => crate::skia::BlendMode::Screen,
        crate::svg::usvg::BlendMode::Overlay => crate::skia::BlendMode::Overlay,
        crate::svg::usvg::BlendMode::Darken => crate::skia::BlendMode::Darken,
        crate::svg::usvg::BlendMode::Lighten => crate::skia::BlendMode::Lighten,
        crate::svg::usvg::BlendMode::ColorDodge => crate::skia::BlendMode::ColorDodge,
        crate::svg::usvg::BlendMode::ColorBurn => crate::skia::BlendMode::ColorBurn,
        crate::svg::usvg::BlendMode::HardLight => crate::skia::BlendMode::HardLight,
        crate::svg::usvg::BlendMode::SoftLight => crate::skia::BlendMode::SoftLight,
        crate::svg::usvg::BlendMode::Difference => crate::skia::BlendMode::Difference,
        crate::svg::usvg::BlendMode::Exclusion => crate::skia::BlendMode::Exclusion,
        crate::svg::usvg::BlendMode::Hue => crate::skia::BlendMode::Hue,
        crate::svg::usvg::BlendMode::Saturation => crate::skia::BlendMode::Saturation,
        crate::svg::usvg::BlendMode::Color => crate::skia::BlendMode::Color,
        crate::svg::usvg::BlendMode::Luminosity => crate::skia::BlendMode::Luminosity,
        crate::svg::usvg::BlendMode::PlusLighter => crate::skia::BlendMode::Plus,
    }
}

#[cfg(test)]
mod tests {

    // Derived from https://github.com/servo/servo/issues/42258.
    #[test]
    fn filter_bbox_outside_int_rect() {
        let svg = r#"<svg filter="url(#f)"><filter id="f" x="2em"><feFlood/></filter><path d="M0 0H1e8V1"/></svg>"#;
        let tree = crate::svg::usvg::Tree::from_str(
            svg,
            &crate::svg::usvg::Options::default(),
            &crate::svg::usvg::Resolvers::default(),
        )
        .unwrap();
        let mut pixmap = crate::skia::Pixmap::new(1, 1).unwrap();

        // Just make sure we don't panic.
        crate::svg::resvg::render(&tree, crate::skia::Transform::identity(), &mut pixmap.as_mut());
    }
}
