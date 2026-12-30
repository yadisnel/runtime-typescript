//! The images that the tests compare with.

use rt_image::Image;
use rt_raster::skia::{ColorU8, IntSize, Mask, Pixmap, Premultiplied};

const MOST_PIXELS: usize = 1 << 24;

/// The image `name` of `tests/skia/images`.
fn decoded(name: &str) -> Image {
    let path = format!("{}/tests/skia/images/{name}", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    rt_image::png::decode(&file, MOST_PIXELS).unwrap_or_else(|error| panic!("{path}: {error:?}"))
}

/// The greys of the image `name`.
pub fn load_mask(name: &str) -> Option<Mask> {
    let image = decoded(name);
    let (pixels, _) = image.pixels().as_chunks::<4>();
    let data = pixels.iter().map(|&[grey, ..]| grey).collect();
    Mask::from_vec(data, IntSize::from_wh(image.width(), image.height())?)
}

/// The image `name` with its colours multiplied by their alpha.
pub fn load_png(name: &str) -> Option<Pixmap> {
    let image = decoded(name);
    let (pixels, _) = image.pixels().as_chunks::<4>();
    let data = pixels.iter().flat_map(|&[red, green, blue, alpha]| {
        let color = ColorU8::from_rgba(red, green, blue, alpha).premultiply();
        [color.red(), color.green(), color.blue(), color.alpha()]
    });
    Pixmap::from_vec(data.collect(), IntSize::from_wh(image.width(), image.height())?)
}
