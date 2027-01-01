// Copyright 2019 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::svg::resvg::budget::Budget;
use crate::svg::resvg::render::Context;

pub(crate) fn apply(
    clip: &crate::svg::usvg::ClipPath,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::Pixmap,
    budget: &Budget,
) -> Option<()> {
    budget.spend_layer(pixmap.width(), pixmap.height())?;
    let mut clip_pixmap = crate::skia::Pixmap::new(pixmap.width(), pixmap.height()).unwrap();

    draw_children(clip.root(), transform.pre_concat(clip.transform()), &mut clip_pixmap.as_mut(), budget);

    if let Some(clip) = clip.clip_path() {
        apply(clip, transform, pixmap, budget)?;
    }

    let mask = crate::skia::Mask::from_pixmap(clip_pixmap.as_ref(), crate::skia::MaskType::Alpha);
    pixmap.apply_mask(&mask);
    Some(())
}

fn draw_children(
    parent: &crate::svg::usvg::Group,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
    budget: &Budget,
) {
    for child in parent.children() {
        if budget.spend(1).is_none() {
            return;
        }

        match child {
            crate::svg::usvg::Node::Path(path) => {
                if !path.is_visible() {
                    continue;
                }

                // We could use any values here. They will not be used anyway.
                let ctx = Context {
                    max_bbox: crate::skia::IntRect::from_xywh(0, 0, 1, 1).unwrap(),
                    needed_bbox: crate::skia::IntRect::from_xywh(0, 0, 1, 1).unwrap(),
                    budget,
                };

                crate::svg::resvg::path::fill_path(path, crate::skia::BlendMode::SourceOver, &ctx, transform, pixmap);
            }
            crate::svg::usvg::Node::Text(text) => {
                draw_children(text.flattened(), transform, pixmap, budget);
            }
            crate::svg::usvg::Node::Group(group) => {
                let transform = transform.pre_concat(group.transform());

                if let Some(clip) = group.clip_path() {
                    // If a `clipPath` child also has a `clip-path`
                    // then we should render this child on a new canvas,
                    // clip it, and only then draw it to the `clipPath`.
                    clip_group(group, clip, transform, pixmap, budget);
                } else {
                    draw_children(group, transform, pixmap, budget);
                }
            }
            _ => {}
        }
    }
}

fn clip_group(
    children: &crate::svg::usvg::Group,
    clip: &crate::svg::usvg::ClipPath,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
    budget: &Budget,
) -> Option<()> {
    budget.spend_layer(pixmap.width(), pixmap.height())?;
    let mut clip_pixmap = crate::skia::Pixmap::new(pixmap.width(), pixmap.height()).unwrap();

    draw_children(children, transform, &mut clip_pixmap.as_mut(), budget);
    apply(clip, transform, &mut clip_pixmap, budget)?;

    pixmap.draw_pixmap(
        0,
        0,
        clip_pixmap.as_ref(),
        &crate::skia::PixmapPaint::default(),
        crate::skia::Transform::identity(),
        None,
    );

    Some(())
}
