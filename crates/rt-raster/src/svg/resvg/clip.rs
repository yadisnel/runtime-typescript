// Copyright 2019 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::svg::resvg::render::Context;

pub(crate) fn apply(
    clip: &crate::svg::usvg::ClipPath,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::Pixmap,
) {
    let mut clip_pixmap = crate::skia::Pixmap::new(pixmap.width(), pixmap.height()).unwrap();

    draw_children(clip.root(), transform.pre_concat(clip.transform()), &mut clip_pixmap.as_mut());

    if let Some(clip) = clip.clip_path() {
        apply(clip, transform, pixmap);
    }

    let mask = crate::skia::Mask::from_pixmap(clip_pixmap.as_ref(), crate::skia::MaskType::Alpha);
    pixmap.apply_mask(&mask);
}

fn draw_children(
    parent: &crate::svg::usvg::Group,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) {
    for child in parent.children() {
        match child {
            crate::svg::usvg::Node::Path(path) => {
                if !path.is_visible() {
                    continue;
                }

                // We could use any values here. They will not be used anyway.
                let ctx = Context {
                    max_bbox: crate::skia::IntRect::from_xywh(0, 0, 1, 1).unwrap(),
                    needed_bbox: crate::skia::IntRect::from_xywh(0, 0, 1, 1).unwrap(),
                };

                crate::svg::resvg::path::fill_path(path, crate::skia::BlendMode::SourceOver, &ctx, transform, pixmap);
            }
            crate::svg::usvg::Node::Text(text) => {
                draw_children(text.flattened(), transform, pixmap);
            }
            crate::svg::usvg::Node::Group(group) => {
                let transform = transform.pre_concat(group.transform());

                if let Some(clip) = group.clip_path() {
                    // If a `clipPath` child also has a `clip-path`
                    // then we should render this child on a new canvas,
                    // clip it, and only then draw it to the `clipPath`.
                    clip_group(group, clip, transform, pixmap);
                } else {
                    draw_children(group, transform, pixmap);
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
) -> Option<()> {
    let mut clip_pixmap = crate::skia::Pixmap::new(pixmap.width(), pixmap.height()).unwrap();

    draw_children(children, transform, &mut clip_pixmap.as_mut());
    apply(clip, transform, &mut clip_pixmap);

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
