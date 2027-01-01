//! Images: what is in a file, its pixels, and the same pixels at another size.

#![forbid(unsafe_code)]

pub mod avif;
mod bytes;
mod colour;
pub mod gif;
pub mod jpeg;
pub mod png;
mod resize;
pub mod webp;

pub use resize::resized;

use std::borrow::Cow;
use std::fmt;

/// The bytes of a pixel: red, green, blue and alpha, which does not multiply the others.
pub const CHANNELS: usize = 4;

/// The most pixels of a side: what the 16 bits of a side of a JPEG or of a GIF hold.
pub const MOST_SIDE: u32 = u16::MAX as u32;

/// The pixels of an image, by rows from the top, with the colours of sRGB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Image {
    /// The image of `width` by `height` with `pixels`; nothing when it has none or there are not [`CHANNELS`] bytes for
    /// each one.
    #[must_use]
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let length = area(width, height)?.checked_mul(CHANNELS)?;
        (length > 0 && length == pixels.len()).then_some(Self { width, height, pixels })
    }

    /// How many pixels a row has.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// How many rows there are.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The bytes of the pixels.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Whether every pixel hides what is behind it.
    #[must_use]
    pub fn is_opaque(&self) -> bool {
        self.pixels.as_chunks::<CHANNELS>().0.iter().all(|pixel| pixel[CHANNELS - 1] == u8::MAX)
    }
}

/// Why a file gives no image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// It ends before the image does.
    Truncated,
    /// It breaks a rule of its format, which the text names.
    Invalid(Cow<'static, str>),
    /// It has more pixels than the program takes, or a side longer than [`MOST_SIDE`].
    TooLarge,
}

impl Error {
    /// The file breaks the rule that `what` names.
    pub(crate) const fn invalid(what: &'static str) -> Self {
        Self::Invalid(Cow::Borrowed(what))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("the file ends before the image does"),
            Self::Invalid(what) => f.write_str(what),
            Self::TooLarge => f.write_str("the image has too many pixels"),
        }
    }
}

impl std::error::Error for Error {}

/// How many pixels there are in `width` by `height`.
fn area(width: u32, height: u32) -> Option<usize> {
    index(width).checked_mul(index(height))
}

/// The pixels of an image of `width` by `height`, when they are at least one and at most `most` and no side is too
/// long.
fn checked_area(width: u32, height: u32, most: usize) -> Result<usize, Error> {
    match area(width, height) {
        Some(0) => Err(Error::invalid("an image without pixels")),
        Some(pixels) if pixels <= most && width.max(height) <= MOST_SIDE => Ok(pixels),
        _ => Err(Error::TooLarge),
    }
}

/// A size as the place that it is in memory.
fn index(value: u32) -> usize {
    value as usize
}
