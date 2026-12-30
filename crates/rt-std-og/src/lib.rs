//! The social images of 068 (FR-005, D-043): a tree of boxes, text and pictures with the styles of its contract, drawn
//! as a PNG.
//!
//! ```
//! use rt_std_og::{Element, Kind, Options, render};
//!
//! let style = [("background", "linear-gradient(to right, #0b1120, #1e3a8a)"), ("padding", "48px")];
//! let root = Element::new(Kind::Box, &style, Vec::new());
//! let png = render(&root, &Options { width: 1200, height: 630, fonts: &[] })?;
//! assert_eq!(&png[1..4], b"PNG");
//! # Ok::<(), rt_std_og::Error>(())
//! ```
#![forbid(unsafe_code)]

mod build;
pub mod calls;
#[cfg(test)]
mod chrome_test;
mod error;
mod flex;
mod font;
mod gradient;
mod html;
mod items;
mod number;
mod paint;
mod paragraph;
mod picture;
mod round;
mod style;
mod tree;

use rt_image::{Image, png};

pub use error::Error;
pub use font::Font;

/// What an element is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A box with other elements inside.
    Box,
    /// Text of its own style inside a line.
    Span,
    /// A picture: a file in PNG, JPEG, WebP, GIF or SVG.
    Image(Vec<u8>),
}

/// A part of what an element has inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// Another element.
    Element(Element),
    /// Text.
    Text(String),
}

/// An element with its style and what is inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// What it is.
    pub kind: Kind,
    /// The names of its properties in CSS and their values, in order.
    pub style: Vec<(String, String)>,
    /// What it has inside.
    pub children: Vec<Node>,
}

impl Element {
    /// An element of `kind` with `style` and `children`.
    pub fn new(kind: Kind, style: &[(&str, &str)], children: Vec<Node>) -> Self {
        let style = style.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
        Self { kind, style, children }
    }
}

/// The size of an image and the fonts of its text.
#[derive(Clone, Copy, Debug)]
pub struct Options<'a> {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The fonts, by preference for the characters that the font of the style does not have.
    pub fonts: &'a [Font<'a>],
}

/// The PNG of `root`, which is as large as the image.
///
/// # Errors
///
/// When a property or its value is not one of the contract, a file does not read, there is text without fonts or the
/// size is zero or larger than [`MOST_PIXELS`].
pub fn render(root: &Element, options: &Options<'_>) -> Result<Vec<u8>, Error> {
    let pixels = draw(root, options)?;
    Ok(png::encode(&pixels))
}

/// The most pixels of an image.
pub const MOST_PIXELS: u32 = 16_777_216;

/// The pixels of `root`, as [`render`] writes them.
///
/// # Errors
///
/// As [`render`].
pub fn draw(root: &Element, options: &Options<'_>) -> Result<Image, Error> {
    let (width, height) = (options.width, options.height);
    if width.checked_mul(height).is_none_or(|area| area == 0 || area > MOST_PIXELS) {
        return Err(Error::Size);
    }
    let fonts = font::Fonts::new(options.fonts)?;
    let tree = build::tree(root, &fonts)?;
    let size = [number::whole(width), number::whole(height)];
    let pixels = paint::paint(&tree, &tree.placed(size), (width, height)).ok_or(Error::Size)?;
    Image::new(width, height, pixels.take_demultiplied()).ok_or(Error::Size)
}
