// Copyright 2019 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::svg::resvg::render::Context;

pub(crate) fn render(
    path: &crate::svg::usvg::Path,
    blend_mode: crate::skia::BlendMode,
    ctx: &Context,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) {
    if !path.is_visible() {
        return;
    }

    if path.paint_order() == crate::svg::usvg::PaintOrder::FillAndStroke {
        fill_path(path, blend_mode, ctx, transform, pixmap);
        stroke_path(path, blend_mode, ctx, transform, pixmap);
    } else {
        stroke_path(path, blend_mode, ctx, transform, pixmap);
        fill_path(path, blend_mode, ctx, transform, pixmap);
    }
}

pub(crate) fn fill_path(
    path: &crate::svg::usvg::Path,
    blend_mode: crate::skia::BlendMode,
    ctx: &Context,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) -> Option<()> {
    let fill = path.fill()?;
    ctx.budget.spend_path(path, None, transform, (pixmap.width(), pixmap.height()))?;

    // Horizontal and vertical lines cannot be filled. Skip.
    if path.data().bounds().width() == 0.0 || path.data().bounds().height() == 0.0 {
        return None;
    }

    let rule = match fill.rule() {
        crate::svg::usvg::FillRule::NonZero => crate::skia::FillRule::Winding,
        crate::svg::usvg::FillRule::EvenOdd => crate::skia::FillRule::EvenOdd,
    };

    let pattern_pixmap;
    let mut paint = crate::skia::Paint::default();
    match fill.paint() {
        crate::svg::usvg::Paint::Color(c) => {
            paint.set_color_rgba8(c.red, c.green, c.blue, fill.opacity().to_u8());
        }
        crate::svg::usvg::Paint::LinearGradient(lg) => {
            paint.shader = convert_linear_gradient(lg, fill.opacity())?;
        }
        crate::svg::usvg::Paint::RadialGradient(rg) => {
            paint.shader = convert_radial_gradient(rg, fill.opacity())?;
        }
        crate::svg::usvg::Paint::Pattern(pattern) => {
            let (patt_pix, patt_ts) = render_pattern_pixmap(pattern, ctx, transform)?;

            pattern_pixmap = patt_pix;
            paint.shader = crate::skia::Pattern::new(
                pattern_pixmap.as_ref(),
                crate::skia::SpreadMode::Repeat,
                crate::skia::FilterQuality::Bicubic,
                fill.opacity().get(),
                patt_ts,
            );
        }
    }
    paint.anti_alias = path.rendering_mode().use_shape_antialiasing();
    paint.blend_mode = blend_mode;

    pixmap.fill_path(path.data(), &paint, rule, transform, None);
    Some(())
}

fn stroke_path(
    path: &crate::svg::usvg::Path,
    blend_mode: crate::skia::BlendMode,
    ctx: &Context,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
) -> Option<()> {
    let stroke = path.stroke()?;
    ctx.budget.spend_path(path, Some(stroke), transform, (pixmap.width(), pixmap.height()))?;
    let pattern_pixmap;
    let mut paint = crate::skia::Paint::default();
    match stroke.paint() {
        crate::svg::usvg::Paint::Color(c) => {
            paint.set_color_rgba8(c.red, c.green, c.blue, stroke.opacity().to_u8());
        }
        crate::svg::usvg::Paint::LinearGradient(lg) => {
            paint.shader = convert_linear_gradient(lg, stroke.opacity())?;
        }
        crate::svg::usvg::Paint::RadialGradient(rg) => {
            paint.shader = convert_radial_gradient(rg, stroke.opacity())?;
        }
        crate::svg::usvg::Paint::Pattern(pattern) => {
            let (patt_pix, patt_ts) = render_pattern_pixmap(pattern, ctx, transform)?;

            pattern_pixmap = patt_pix;
            paint.shader = crate::skia::Pattern::new(
                pattern_pixmap.as_ref(),
                crate::skia::SpreadMode::Repeat,
                crate::skia::FilterQuality::Bicubic,
                stroke.opacity().get(),
                patt_ts,
            );
        }
    }
    paint.anti_alias = path.rendering_mode().use_shape_antialiasing();
    paint.blend_mode = blend_mode;

    pixmap.stroke_path(path.data(), &paint, &stroke.to_tiny_skia(), transform, None);

    Some(())
}

fn convert_linear_gradient(
    gradient: &crate::svg::usvg::LinearGradient,
    opacity: crate::svg::usvg::Opacity,
) -> Option<crate::skia::Shader<'_>> {
    let (mode, points) = convert_base_gradient(gradient, opacity)?;

    let shader = crate::skia::LinearGradient::new(
        (gradient.x1(), gradient.y1()).into(),
        (gradient.x2(), gradient.y2()).into(),
        points,
        mode,
        gradient.transform(),
    )?;

    Some(shader)
}

fn convert_radial_gradient(
    gradient: &crate::svg::usvg::RadialGradient,
    opacity: crate::svg::usvg::Opacity,
) -> Option<crate::skia::Shader<'_>> {
    let (mode, points) = convert_base_gradient(gradient, opacity)?;

    let shader = crate::skia::RadialGradient::new(
        (gradient.fx(), gradient.fy()).into(),
        gradient.fr().get(),
        (gradient.cx(), gradient.cy()).into(),
        gradient.r().get(),
        points,
        mode,
        gradient.transform(),
    )?;

    Some(shader)
}

fn convert_base_gradient(
    gradient: &crate::svg::usvg::BaseGradient,
    opacity: crate::svg::usvg::Opacity,
) -> Option<(crate::skia::SpreadMode, Vec<crate::skia::GradientStop>)> {
    let mode = match gradient.spread_method() {
        crate::svg::usvg::SpreadMethod::Pad => crate::skia::SpreadMode::Pad,
        crate::svg::usvg::SpreadMethod::Reflect => crate::skia::SpreadMode::Reflect,
        crate::svg::usvg::SpreadMethod::Repeat => crate::skia::SpreadMode::Repeat,
    };

    let mut points = Vec::with_capacity(gradient.stops().len());
    for stop in gradient.stops() {
        let alpha = stop.opacity() * opacity;
        let color =
            crate::skia::Color::from_rgba8(stop.color().red, stop.color().green, stop.color().blue, alpha.to_u8());
        points.push((stop.offset().get(), color));
    }

    if gradient.color_interpolation() == crate::svg::usvg::ColorInterpolation::LinearRGB {
        points = linear_rgb_stops(&points);
    }

    let points = points.into_iter().map(|(offset, color)| crate::skia::GradientStop::new(offset, color)).collect();

    Some((mode, points))
}

fn linear_rgb_stops(stops: &[(f32, crate::skia::Color)]) -> Vec<(f32, crate::skia::Color)> {
    const MAX_DEPTH: u8 = 8;
    const TOLERANCE: f32 = 0.5 / 255.0;

    type Rgba = [f32; 4];

    fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }

    fn to_linear(c: Rgba) -> Rgba {
        let f = |v: f32| {
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        [f(c[0]), f(c[1]), f(c[2]), c[3]]
    }

    fn to_srgb(c: Rgba) -> Rgba {
        let f = |v: f32| {
            if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
        };
        [f(c[0]), f(c[1]), f(c[2]), c[3]]
    }

    fn split(
        (a, b): (Rgba, Rgba),
        (pos_a, pos_b): (f32, f32),
        (t0, c0): (f32, Rgba),
        (t1, c1): (f32, Rgba),
        depth: u8,
        out: &mut Vec<(f32, crate::skia::Color)>,
    ) {
        let t = (t0 + t1) / 2.0;
        let exact = to_srgb(mix(a, b, t));
        let approx = mix(c0, c1, 0.5);
        let close = (0..3).all(|i| (exact[i] - approx[i]).abs() <= TOLERANCE);
        if close || depth == MAX_DEPTH {
            return;
        }

        split((a, b), (pos_a, pos_b), (t0, c0), (t, exact), depth + 1, out);
        if let Some(color) = crate::skia::Color::from_rgba(exact[0], exact[1], exact[2], exact[3]) {
            out.push((pos_a + (pos_b - pos_a) * t, color));
        }
        split((a, b), (pos_a, pos_b), (t, exact), (t1, c1), depth + 1, out);
    }

    let rgba = |c: crate::skia::Color| [c.red(), c.green(), c.blue(), c.alpha()];

    let mut out = Vec::with_capacity(stops.len());
    for pair in stops.windows(2) {
        let (c0, c1) = (rgba(pair[0].1), rgba(pair[1].1));
        let positions = (pair[0].0, pair[1].0);
        out.push(pair[0]);
        if positions.0 < positions.1 {
            let colors = (to_linear(c0), to_linear(c1));
            split(colors, positions, (0.0, c0), (1.0, c1), 0, &mut out);
        }
    }
    out.extend(stops.last());
    out
}

fn render_pattern_pixmap(
    pattern: &crate::svg::usvg::Pattern,
    ctx: &Context,
    transform: crate::skia::Transform,
) -> Option<(crate::skia::Pixmap, crate::skia::Transform)> {
    let (sx, sy) = {
        let ts2 = transform.pre_concat(pattern.transform());
        ts2.get_scale()
    };

    let rect = pattern.rect();
    let img_size =
        crate::skia::IntSize::from_wh((rect.width() * sx).round() as u32, (rect.height() * sy).round() as u32)?;
    ctx.budget.spend_layer(img_size.width(), img_size.height())?;
    let mut pixmap = crate::skia::Pixmap::new(img_size.width(), img_size.height())?;

    let sx = img_size.width() as f32 / rect.width();
    let sy = img_size.height() as f32 / rect.height();
    let transform = crate::skia::Transform::from_scale(sx, sy);
    let ctx = Context {
        max_bbox: ctx.max_bbox,
        needed_bbox: crate::skia::IntRect::from_xywh(0, 0, pixmap.width(), pixmap.height())?,
        budget: ctx.budget,
    };
    crate::svg::resvg::render::render_nodes(pattern.root(), &ctx, transform, &mut pixmap.as_mut());

    let mut ts = crate::skia::Transform::default();
    ts = ts.pre_concat(pattern.transform());
    ts = ts.pre_translate(rect.x(), rect.y());
    ts = ts.pre_scale(1.0 / sx, 1.0 / sy);

    Some((pixmap, ts))
}
