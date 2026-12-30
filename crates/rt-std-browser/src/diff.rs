//! The visual comparison of two screenshots (055 FR-013): how many pixels a person sees as different.
//!
//! The distance between two colours is that of the YIQ space, which weighs what the eye tells apart (Kotsarenko and Ramos,
//! "Measuring perceived color difference using YIQ NTSC transmission color space in mobile applications", 2010). A pixel
//! of the edge of a shape that only smooths it in another way is no difference.

/// The bytes of a pixel: red, green, blue and alpha.
const CHANNELS: usize = 4;
/// The greatest distance between two colours: that of black and white.
const GREATEST: f64 = 35215.0;
/// The part of the greatest distance, squared, from which two colours are different.
const THRESHOLD: f64 = 0.1 * 0.1;
/// How many neighbours of the same colour a pixel of a flat zone has.
const FLAT: usize = 3;
/// The colour of a difference in its image, and how much of the screenshot is seen behind.
const MARK: [u8; CHANNELS] = [255, 0, 0, 255];
/// The first image is that many times fainter.
const FADED: u32 = 10;

/// An image with four bytes for each pixel, row by row.
#[derive(Clone, Copy, Debug)]
pub struct Image<'p> {
    width: usize,
    height: usize,
    pixels: &'p [u8],
}

impl<'p> Image<'p> {
    /// The image of `pixels`; none when they are not those of its size.
    #[must_use]
    pub fn new(width: usize, height: usize, pixels: &'p [u8]) -> Option<Self> {
        let size = width.checked_mul(height)?.checked_mul(CHANNELS)?;
        (pixels.len() == size).then_some(Self { width, height, pixels })
    }

    fn at(&self, x: usize, y: usize) -> [f64; 3] {
        let start = (y * self.width + x) * CHANNELS;
        let [red, green, blue, alpha] = [0, 1, 2, 3].map(|channel| f64::from(self.pixels[start + channel]));
        // What is behind a screenshot is white.
        [red, green, blue].map(|value| 255.0 + (value - 255.0) * alpha / 255.0)
    }

    /// The light of a pixel of the first image, faded.
    fn faded(&self, x: usize, y: usize) -> u8 {
        /// The parts that the light of a channel is counted in.
        const PARTS: [u32; 3] = [299, 587, 114];
        const WHOLE: u32 = 1000;
        let start = (y * self.width + x) * CHANNELS;
        let channels = &self.pixels[start..start + CHANNELS];
        let dark: u32 = channels.iter().zip(PARTS).map(|(channel, part)| u32::from(u8::MAX - channel) * part).sum();
        // What is behind a screenshot is white.
        let dark = dark * u32::from(channels[3]) / u32::from(u8::MAX);
        u8::MAX - u8::try_from(dark / WHOLE / FADED).unwrap_or(u8::MAX)
    }

    /// The places around one, inside the image.
    fn around(&self, x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> + use<> {
        let columns = x.saturating_sub(1)..=(x + 1).min(self.width - 1);
        let rows = y.saturating_sub(1)..=(y + 1).min(self.height - 1);
        rows.flat_map(move |row| columns.clone().map(move |column| (column, row))).filter(move |place| *place != (x, y))
    }

    /// Whether a pixel is in a zone of one colour.
    fn is_flat(&self, x: usize, y: usize) -> bool {
        let own = self.at(x, y);
        let is_own = |(column, row): &(usize, usize)| distance(self.at(*column, *row), own) == 0.0;
        self.around(x, y).filter(is_own).count() >= FLAT
    }

    /// Whether a pixel may be there only to smooth an edge: it is between a darker and a lighter one, and one of the two
    /// is in a flat zone of both images.
    fn smooths(&self, other: &Self, x: usize, y: usize) -> bool {
        let own = luma(self.at(x, y));
        let steps = self.around(x, y).map(|(column, row)| (luma(self.at(column, row)) - own, column, row));
        let steps: Vec<(f64, usize, usize)> = steps.collect();
        if steps.iter().filter(|(step, ..)| *step == 0.0).count() >= FLAT {
            return false;
        }
        let darkest = steps.iter().copied().min_by(|one, two| one.0.total_cmp(&two.0));
        let lightest = steps.iter().copied().max_by(|one, two| one.0.total_cmp(&two.0));
        let (Some(darkest), Some(lightest)) = (darkest, lightest) else { return false };
        let is_edge = |(_, column, row): (f64, usize, usize)| self.is_flat(column, row) && other.is_flat(column, row);
        darkest.0 < 0.0 && lightest.0 > 0.0 && (is_edge(darkest) || is_edge(lightest))
    }
}

fn luma([red, green, blue]: [f64; 3]) -> f64 {
    red * 0.298_895_31 + green * 0.586_622_47 + blue * 0.114_482_23
}

/// The square of the distance between two colours, from 0 to [`GREATEST`].
fn distance(one: [f64; 3], two: [f64; 3]) -> f64 {
    let [red, green, blue] = [0, 1, 2].map(|channel| one[channel] - two[channel]);
    let y = luma([red, green, blue]);
    let i = red * 0.595_977_99 - green * 0.274_176_10 - blue * 0.321_801_89;
    let q = red * 0.211_470_17 - green * 0.522_617_11 + blue * 0.311_146_94;
    0.5053 * y * y + 0.299 * i * i + 0.1957 * q * q
}

/// What two images do not share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// How many pixels are different.
    pub count: usize,
    /// The first image, faded, with the different pixels in red.
    pub pixels: Vec<u8>,
}

impl Difference {
    /// The part of the pixels that are different, from 0 to 1.
    #[must_use]
    pub fn ratio(&self) -> f64 {
        // An image has far fewer pixels than an `u32` counts.
        let many = |count: usize| f64::from(u32::try_from(count).unwrap_or(u32::MAX));
        let total = self.pixels.len() / CHANNELS;
        if total == 0 { 0.0 } else { many(self.count) / many(total) }
    }
}

/// Compares two images; none when their sizes are different.
#[must_use]
pub fn compare(before: &Image<'_>, after: &Image<'_>) -> Option<Difference> {
    if (before.width, before.height) != (after.width, after.height) {
        return None;
    }
    let mut difference = Difference { count: 0, pixels: Vec::with_capacity(before.pixels.len()) };
    for y in 0..before.height {
        for x in 0..before.width {
            let is_other = distance(before.at(x, y), after.at(x, y)) > GREATEST * THRESHOLD
                && !before.smooths(after, x, y)
                && !after.smooths(before, x, y);
            difference.count += usize::from(is_other);
            let grey = before.faded(x, y);
            difference.pixels.extend(if is_other { MARK } else { [grey, grey, grey, 255] });
        }
    }
    Some(difference)
}

#[cfg(test)]
mod tests {
    use super::{Difference, Image, MARK, compare};

    const WHITE: [u8; 4] = [255; 4];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const SIDE: usize = 6;

    fn image(paint: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..SIDE * SIDE).flat_map(|at| paint(at % SIDE, at / SIDE)).collect()
    }

    fn difference(before: &[u8], after: &[u8]) -> Difference {
        let of = |pixels| Image::new(SIDE, SIDE, pixels).expect("an image");
        compare(&of(before), &of(after)).expect("the same size")
    }

    #[test]
    fn an_image_is_the_same_as_itself_and_as_one_that_nobody_tells_apart() {
        let grey = image(|_, _| [100, 100, 100, 255]);
        assert_eq!(difference(&grey, &grey).count, 0);
        assert_eq!(difference(&grey, &image(|_, _| [102, 101, 100, 255])).count, 0);
    }

    #[test]
    fn a_block_of_another_colour_is_counted_and_marked() {
        let white = image(|_, _| WHITE);
        let block = image(|x, y| if x < 3 && y < 3 { BLACK } else { WHITE });
        let found = difference(&white, &block);
        assert_eq!((found.count, found.ratio()), (9, 0.25));
        assert_eq!(found.pixels[..4], MARK);
        assert_eq!(found.pixels[4 * (SIDE * SIDE - 1)..], WHITE);
    }

    #[test]
    fn an_edge_that_is_smoothed_in_another_way_is_no_difference() {
        let edge = |middle: u8| {
            image(move |x, _| match x {
                0..3 => BLACK,
                3 => [middle, middle, middle, 255],
                _ => WHITE,
            })
        };
        assert_eq!(difference(&edge(90), &edge(170)).count, 0);
        // The edge itself is in another place.
        let moved = image(|x, _| if x < 5 { BLACK } else { WHITE });
        assert!(difference(&edge(90), &moved).count > 0);
    }

    #[test]
    fn a_transparent_pixel_is_white() {
        assert_eq!(difference(&image(|_, _| [0; 4]), &image(|_, _| WHITE)).count, 0);
    }

    #[test]
    fn images_of_other_sizes_have_no_difference_to_tell() {
        let pixels = image(|_, _| WHITE);
        assert!(Image::new(SIDE, SIDE + 1, &pixels).is_none());
        let (whole, half) = (Image::new(SIDE, SIDE, &pixels), Image::new(SIDE, 3, &pixels[..SIDE * 3 * 4]));
        assert_eq!(compare(&whole.expect("an image"), &half.expect("an image")), None);
        let nothing = Image::new(0, 0, &[]).expect("an empty image");
        assert_eq!(compare(&nothing, &nothing).map(|found| found.ratio()), Some(0.0));
    }
}
