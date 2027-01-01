//! What `rt:storage` does with images, over the codecs of `rt-image`.

use rt_image::{CHANNELS, Image, MOST_SIDE, avif, gif, jpeg, png, resized, webp};

/// The most pixels of an image, both the one that is read and the one that is made.
pub const MOST_PIXELS: usize = 100_000_000;
/// The quality of a file when nothing says another one.
pub const USUAL_QUALITY: u8 = 80;
/// The names of the kinds of an AVIF: an image and several of them.
const AVIF: [&[u8]; 2] = [b"avif", b"avis"];

/// The format of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// AVIF.
    Avif,
    /// WebP.
    Webp,
    /// JPEG.
    Jpeg,
    /// PNG.
    Png,
    /// GIF, which is read and not written.
    Gif,
}

impl Format {
    /// Every format that is written, in the order of the numbers of `std/storage/image.ts`.
    pub const WRITTEN: [Self; 4] = [Self::Avif, Self::Webp, Self::Jpeg, Self::Png];

    /// The format that the first bytes of `file` say.
    #[must_use]
    pub fn of(file: &[u8]) -> Option<Self> {
        if file.starts_with(&png::SIGNATURE) {
            Some(Self::Png)
        } else if file.starts_with(&jpeg::SIGNATURE) {
            Some(Self::Jpeg)
        } else if file.starts_with(b"GIF87a") || file.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if file.starts_with(b"RIFF") && file.get(8..12) == Some(b"WEBP") {
            Some(Self::Webp)
        } else {
            is_avif(file).then_some(Self::Avif)
        }
    }

    /// Its name in the program.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Avif => "avif",
            Self::Webp => "webp",
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Gif => "gif",
        }
    }
}

/// Whether the first box of `file` names AVIF, as its kind or as one of those that it can be read as.
fn is_avif(file: &[u8]) -> bool {
    let Some((length, rest)) = file.split_first_chunk::<4>() else { return false };
    let length = usize::try_from(u32::from_be_bytes(*length)).unwrap_or(usize::MAX);
    let Some(kinds) = rest.strip_prefix(b"ftyp") else { return false };
    let kinds = &kinds[..kinds.len().min(length.saturating_sub(8))];
    // The second place is a version.
    kinds.as_chunks::<4>().0.iter().enumerate().any(|(at, kind)| at != 1 && AVIF.contains(&kind.as_slice()))
}

/// How an image takes the place of `width` by `height` when its sides have another proportion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// It fills the place, and what is left over on two of its sides is cut.
    #[default]
    Cover,
    /// It is whole and in the middle, with clear pixels at two of its sides.
    Contain,
    /// It is whole, and the result is no larger than it.
    Inside,
}

impl Fit {
    /// Every one, in the order of the numbers of `std/storage/image.ts`.
    pub const ALL: [Self; 3] = [Self::Cover, Self::Contain, Self::Inside];
}

/// What to make of an image.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// The sides of the result. One that is not given follows the other one, and with none the size stays.
    pub width: Option<u32>,
    /// The height.
    pub height: Option<u32>,
    /// What to do when both are given.
    pub fit: Fit,
    /// The format, or none for the one of the file, and PNG for a GIF.
    pub format: Option<Format>,
    /// From 1 to 100, or none for [`USUAL_QUALITY`]. A PNG loses nothing with any of them.
    pub quality: Option<u8>,
}

/// Why there is no image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not an image that is read.
    Input,
    /// The image, or the one that it would be, has more pixels than [`MOST_PIXELS`] or a side that its format has not.
    TooLarge,
    /// A side of 0, or a quality out of its limits.
    Options,
}

impl From<rt_image::Error> for Error {
    fn from(error: rt_image::Error) -> Self {
        if error == rt_image::Error::TooLarge { Self::TooLarge } else { Self::Input }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Input => "the bytes are not an image that can be read",
            Self::TooLarge => "the image has too many pixels",
            Self::Options => "a side is 1 at least, and the quality goes from 1 to 100",
        })
    }
}

impl std::error::Error for Error {}

/// The format of `file` and the size with which it is shown, or none when it is no image that is known.
#[must_use]
pub fn probe(file: &[u8]) -> Option<(Format, u32, u32)> {
    let format = Format::of(file)?;
    let size = match format {
        Format::Avif => avif::size(file),
        Format::Webp => webp::size(file),
        Format::Jpeg => jpeg::size(file),
        Format::Png => png::size(file),
        Format::Gif => gif::size(file),
    };
    let (width, height) = size.ok()?;
    Some((format, width, height))
}

fn read(file: &[u8], most: usize) -> Result<(Format, Image), Error> {
    let format = Format::of(file).ok_or(Error::Input)?;
    let image = match format {
        // Its colours are not read.
        Format::Avif => return Err(Error::Input),
        Format::Webp => webp::decode(file, most),
        Format::Jpeg => jpeg::decode(file, most),
        Format::Png => png::decode(file, most),
        Format::Gif => gif::decode(file, most),
    };
    Ok((format, image?))
}

fn written(image: &Image, format: Format, quality: u8) -> Result<Vec<u8>, Error> {
    Ok(match format {
        Format::Avif => avif::encode(image, quality)?,
        Format::Webp => webp::encode_with_loss(image, quality)?,
        Format::Jpeg => jpeg::encode(image, quality)?,
        Format::Png | Format::Gif => png::encode(image),
    })
}

/// `side` times `by / of`, rounded, and 1 at least.
fn scaled(side: u32, by: u32, of: u32) -> u32 {
    let (side, by, of) = (u64::from(side), u64::from(by), u64::from(of).max(1));
    u32::try_from((side * by + of / 2) / of).unwrap_or(u32::MAX).max(1)
}

/// The size of the whole image inside of a place.
fn inside((width, height): (u32, u32), (across, down): (u32, u32)) -> (u32, u32) {
    let is_wider = u64::from(width) * u64::from(down) > u64::from(height) * u64::from(across);
    if is_wider {
        (across, scaled(height, across, width).min(down))
    } else {
        (scaled(width, down, height).min(across), down)
    }
}

/// The part of `image` at the middle that has `width` by `height`, with clear pixels where it has none.
fn middle(image: &Image, width: u32, height: u32) -> Result<Image, Error> {
    let start = |side: u32, wanted: u32| (i64::from(side) - i64::from(wanted)) / 2;
    let (left, top) = (start(image.width(), width), start(image.height(), height));
    let pixels = image.pixels().as_chunks::<CHANNELS>().0;
    let columns = usize::try_from(image.width()).unwrap_or(usize::MAX);
    let rows: Vec<&[[u8; CHANNELS]]> = pixels.chunks(columns).collect();
    let mut out = Vec::new();
    for y in 0..i64::from(height) {
        let row = usize::try_from(y + top).ok().and_then(|y| rows.get(y));
        out.extend((0..i64::from(width)).map(|x| {
            let pixel = usize::try_from(x + left).ok().and_then(|x| row?.get(x));
            pixel.copied().unwrap_or_default()
        }));
    }
    Image::new(width, height, out.into_flattened()).ok_or(Error::Options)
}

fn checked(width: u32, height: u32, most: usize) -> Result<(u32, u32), Error> {
    let area = u64::from(width) * u64::from(height);
    let is_taken = width.max(height) <= MOST_SIDE && usize::try_from(area).is_ok_and(|area| area <= most);
    if is_taken { Ok((width, height)) } else { Err(Error::TooLarge) }
}

/// `image` with the size that `options` say.
fn sized(image: Image, options: &Options, most: usize) -> Result<Image, Error> {
    let size = (image.width(), image.height());
    let place = match (options.width, options.height) {
        (None, None) => return Ok(image),
        (Some(0), _) | (_, Some(0)) => return Err(Error::Options),
        (Some(width), None) => (width, scaled(size.1, width, size.0)),
        (None, Some(height)) => (scaled(size.0, height, size.1), height),
        (Some(width), Some(height)) => (width, height),
    };
    let (across, down) = checked(place.0, place.1, most)?;
    if options.fit == Fit::Cover {
        // What is left over goes first: a long and thin image would take much memory at the new size.
        let (width, height) = inside(place, size);
        return Ok(resized(&middle(&image, width, height)?, across, down));
    }
    let (width, height) = inside(size, place);
    let whole = resized(&image, width, height);
    if options.fit == Fit::Inside || (width, height) == place { Ok(whole) } else { middle(&whole, across, down) }
}

/// The file that `options` make of the image `file`, whose first frame is the one that counts, when neither of the two
/// has more than `most` pixels.
///
/// # Errors
///
/// When the bytes are not an image that is read, an option is wrong or there are too many pixels.
pub fn transform(file: &[u8], options: &Options, most: usize) -> Result<Vec<u8>, Error> {
    let quality = options.quality.unwrap_or(USUAL_QUALITY);
    if !(1..=100).contains(&quality) {
        return Err(Error::Options);
    }
    let (format, image) = read(file, most)?;
    written(&sized(image, options, most)?, options.format.unwrap_or(format), quality)
}
