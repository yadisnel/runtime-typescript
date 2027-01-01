// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::svg::filtra::cpu;
use crate::svg::filtra::types as ft;
use crate::svg::resvg::budget::Budget;

pub(crate) fn apply(
    filter: &crate::svg::usvg::filter::Filter,
    ts: crate::skia::Transform,
    source: &mut crate::skia::Pixmap,
    budget: &Budget,
) -> Option<()> {
    let (sx, sy) = ts.get_scale();
    let transform = crate::svg::filtra::Transform::new(sx, sy, ts.tx, ts.ty);

    let (width, height) = (source.width(), source.height());
    let pixmap = cpu::PixmapMut::from_data(source.data_mut(), width, height);
    budget.spend(crate::svg::filtra::cost(filter, transform, pixmap.bounds()))?;
    let mut pool = cpu::BufferPool::new(0);
    crate::svg::filtra::apply(filter, pixmap, &mut pool, transform, |root, subregion, rect, data| {
        render_image(root, subregion, transform, (rect, data), budget);
    });
    Some(())
}

fn render_image(
    root: &crate::svg::usvg::Group,
    subregion: ft::Rect,
    transform: crate::svg::filtra::Transform,
    (rect, data): (crate::svg::filtra::IntRect, &mut [u8]),
    budget: &Budget,
) {
    let (width, height) = (rect.width(), rect.height());
    let Some(mut target) = crate::skia::PixmapMut::from_bytes(data, width, height) else {
        return;
    };

    // usvg places the content relative to the top-left corner of the subregion.
    let ts = crate::skia::Transform::from_row(
        transform.sx,
        0.0,
        0.0,
        transform.sy,
        subregion.x * transform.sx + transform.tx - rect.x0 as f32,
        subregion.y * transform.sy + transform.ty - rect.y0 as f32,
    );
    let bbox = crate::skia::IntRect::from_xywh(0, 0, width, height).unwrap();
    let ctx = crate::svg::resvg::render::Context { max_bbox: bbox, needed_bbox: bbox, budget };

    crate::svg::resvg::render::render_nodes(root, &ctx, ts, &mut target);
}
