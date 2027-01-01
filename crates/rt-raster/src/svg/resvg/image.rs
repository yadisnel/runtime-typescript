// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::svg::resvg::budget::{Budget, area};

pub(crate) fn render(
    image: &crate::svg::usvg::Image,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
    budget: &Budget,
) {
    if !image.is_visible() {
        return;
    }

    if let crate::svg::usvg::ImageKind::SVG(tree) = image.kind() {
        render_vector(tree, transform, pixmap, budget);
        return;
    }

    // Its pixels are read, and then each one of the image takes its colour from them.
    let own = image.size().to_int_size();
    let pixels = area(own.width(), own.height()) + area(pixmap.width(), pixmap.height());
    if budget.spend(pixels.saturating_mul(2)).is_some() {
        raster_images::render_raster(image.kind(), transform, image.rendering_mode(), pixmap);
    }
}

fn render_vector(
    tree: &crate::svg::usvg::Tree,
    transform: crate::skia::Transform,
    pixmap: &mut crate::skia::PixmapMut,
    budget: &Budget,
) -> Option<()> {
    budget.spend_layer(pixmap.width(), pixmap.height())?;
    let mut sub_pixmap = crate::skia::Pixmap::new(pixmap.width(), pixmap.height()).unwrap();
    crate::svg::resvg::render_within(tree, transform, &mut sub_pixmap.as_mut(), budget);
    pixmap.draw_pixmap(
        0,
        0,
        sub_pixmap.as_ref(),
        &crate::skia::PixmapPaint::default(),
        crate::skia::Transform::default(),
        None,
    );

    Some(())
}

mod raster_images {
    use crate::svg::resvg::OptionLog;
    use crate::svg::usvg::ImageRendering;

    /// The most pixels that an image inside a drawing may have.
    const MOST_PIXELS: usize = 1 << 26;

    fn decode_raster(image: &crate::svg::usvg::ImageKind) -> Option<crate::skia::Pixmap> {
        match image {
            crate::svg::usvg::ImageKind::SVG(_) => None,
            crate::svg::usvg::ImageKind::JPEG(data) => {
                decode_jpeg(data).log_none(|| crate::svg::log::warn!("Failed to decode a JPEG image."))
            }
            crate::svg::usvg::ImageKind::PNG(data) => {
                decode_png(data).log_none(|| crate::svg::log::warn!("Failed to decode a PNG image."))
            }
            crate::svg::usvg::ImageKind::GIF(data) => {
                decode_gif(data).log_none(|| crate::svg::log::warn!("Failed to decode a GIF image."))
            }
            crate::svg::usvg::ImageKind::WEBP(data) => {
                decode_webp(data).log_none(|| crate::svg::log::warn!("Failed to decode a WebP image."))
            }
        }
    }

    fn decode_png(data: &[u8]) -> Option<crate::skia::Pixmap> {
        let image = rt_image::png::decode(data, MOST_PIXELS).ok()?;
        let mut pixmap = crate::skia::Pixmap::new(image.width(), image.height())?;
        let (pixels, _) = image.pixels().as_chunks::<4>();
        for (to, &[r, g, b, a]) in pixmap.pixels_mut().iter_mut().zip(pixels) {
            *to = crate::skia::ColorU8::from_rgba(r, g, b, a).premultiply();
        }
        Some(pixmap)
    }

    fn decode_jpeg(data: &[u8]) -> Option<crate::skia::Pixmap> {
        drawn(rt_image::jpeg::decode(data, MOST_PIXELS))
    }

    fn decode_gif(data: &[u8]) -> Option<crate::skia::Pixmap> {
        drawn(rt_image::gif::decode(data, MOST_PIXELS))
    }

    fn decode_webp(data: &[u8]) -> Option<crate::skia::Pixmap> {
        drawn(rt_image::webp::decode(data, MOST_PIXELS))
    }

    fn drawn(image: Result<rt_image::Image, rt_image::Error>) -> Option<crate::skia::Pixmap> {
        let image = image.ok()?;
        let mut pixmap = crate::skia::Pixmap::new(image.width(), image.height())?;
        rgba_to_pixmap(image.pixels(), &mut pixmap);
        Some(pixmap)
    }

    fn rgba_to_pixmap(data: &[u8], pixmap: &mut crate::skia::Pixmap) {
        let (pixels, _) = data.as_chunks::<4>();
        for (to, &[r, g, b, alpha]) in pixmap.pixels_mut().iter_mut().zip(pixels) {
            let a = alpha as f64 / 255.0;
            let part = |color: u8| (color as f64 * a + 0.5) as u8;
            *to = [part(r), part(g), part(b), alpha];
        }
    }

    pub(crate) fn render_raster(
        image: &crate::svg::usvg::ImageKind,
        transform: crate::skia::Transform,
        rendering_mode: crate::svg::usvg::ImageRendering,
        pixmap: &mut crate::skia::PixmapMut,
    ) -> Option<()> {
        let raster = decode_raster(image)?;

        let rect = crate::skia::Size::from_wh(raster.width() as f32, raster.height() as f32)?.to_rect(0.0, 0.0)?;

        let quality = match rendering_mode {
            ImageRendering::OptimizeQuality => crate::skia::FilterQuality::Bicubic,
            ImageRendering::OptimizeSpeed => crate::skia::FilterQuality::Nearest,
            ImageRendering::Smooth => crate::skia::FilterQuality::Bilinear,
            ImageRendering::HighQuality => crate::skia::FilterQuality::Bicubic,
            ImageRendering::CrispEdges => crate::skia::FilterQuality::Nearest,
            ImageRendering::Pixelated => crate::skia::FilterQuality::Nearest,
        };

        let pattern = crate::skia::Pattern::new(
            raster.as_ref(),
            crate::skia::SpreadMode::Pad,
            quality,
            1.0,
            crate::skia::Transform::default(),
        );
        let mut paint = crate::skia::Paint::default();
        paint.shader = pattern;

        pixmap.fill_rect(rect, &paint, transform, None);

        Some(())
    }
}
