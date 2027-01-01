//! The pictures of an image.

use rt_image::{Image, gif, jpeg, png, resized, webp};
use rt_raster::skia::{ColorU8, IntSize, Pixmap, Transform};
use rt_raster::svg::resvg;
use rt_raster::svg::usvg::{Options, Resolvers, Tree};

use crate::MOST_PIXELS;
use crate::error::Error;
use crate::number::whole;

/// How many elements of a drawing may be one inside another, with those that each one refers to. A drawing is read and
/// painted from the outside in, over the stack of its thread.
const MOST_DEPTH: u32 = 128;

/// A picture that is read.
pub enum Picture {
    Pixels(Image),
    /// An SVG, which has all its detail at any size.
    Drawing(Box<Tree>),
}

impl Picture {
    /// The picture of `file`, whose first bytes say its format.
    pub fn read(file: &[u8]) -> Result<Self, Error> {
        let most = usize::try_from(MOST_PIXELS).unwrap_or(usize::MAX);
        let image = if file.starts_with(&png::SIGNATURE) {
            png::decode(file, most)
        } else if file.starts_with(&jpeg::SIGNATURE) {
            jpeg::decode(file, most)
        } else if gif::SIGNATURES.iter().any(|signature| file.starts_with(signature)) {
            gif::decode(file, most)
        } else if file.starts_with(b"RIFF") {
            webp::decode(file, most)
        } else {
            let options = Options { max_depth: MOST_DEPTH, ..Options::default() };
            let drawing = Tree::from_data(file, &options, &Resolvers::default());
            return drawing.map(|tree| Self::Drawing(Box::new(tree))).map_err(|_| Error::Picture);
        };
        image.map(Self::Pixels).map_err(|_| Error::Picture)
    }

    /// Its width and its height without a style.
    pub fn size(&self) -> [f32; 2] {
        match self {
            Self::Pixels(image) => [whole(image.width()), whole(image.height())],
            Self::Drawing(tree) => [tree.size().width(), tree.size().height()],
        }
    }

    /// The picture with another size, or nothing when that has too many pixels or a drawing paints too many.
    pub fn drawn(&self, size: IntSize) -> Option<Pixmap> {
        let (width, height) = (size.width(), size.height());
        width.checked_mul(height).filter(|area| *area <= MOST_PIXELS)?;
        let mut pixels = Pixmap::new(width, height)?;
        match self {
            Self::Pixels(image) => {
                let image = resized(image, width, height);
                let colors = image.pixels().as_chunks::<4>().0;
                for (to, [red, green, blue, alpha]) in pixels.pixels_mut().iter_mut().zip(colors) {
                    *to = ColorU8::from_rgba(*red, *green, *blue, *alpha).premultiply();
                }
            }
            Self::Drawing(tree) => {
                let [own_width, own_height] = self.size();
                let larger = Transform::from_scale(whole(width) / own_width, whole(height) / own_height);
                resvg::render(tree, larger, &mut pixels.as_mut())?;
            }
        }
        Some(pixels)
    }
}

#[cfg(test)]
mod tests {
    use rt_raster::skia::Premultiplied as _;

    use super::*;

    #[test]
    fn a_picture_is_read_by_its_first_bytes() {
        let image = Image::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
        let files = [png::encode(&image), jpeg::encode(&image, 90).unwrap(), webp::encode(&image).unwrap()];
        for file in files {
            assert_eq!(Picture::read(&file).map(|read| read.size()), Ok([2.0, 1.0]));
        }
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#0f0"/></svg>"##;
        let drawing = Picture::read(svg).unwrap();
        assert_eq!(drawing.size().map(f32::to_bits), [4.0, 2.0].map(f32::to_bits));
        let drawn = drawing.drawn(IntSize::from_wh(8, 4).unwrap()).unwrap();
        assert!(drawn.pixels().iter().all(|pixel| pixel.green() == 255 && pixel.alpha() == 255));
        for wrong in [&b"RIFF"[..], b"", b"<svg", b"GIF89a", &png::SIGNATURE] {
            assert_eq!(Picture::read(wrong).err(), Some(Error::Picture), "{wrong:?}");
        }
        assert!(drawing.drawn(IntSize::from_wh(5000, 5000).unwrap()).is_none());
    }
}
