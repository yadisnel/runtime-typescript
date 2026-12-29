//! The image of an import (045 FR-003): its size, its blurred placeholder, and the smaller files that a page offers.

use std::sync::OnceLock;

use rt_image::{Error, Image, avif, gif, jpeg, png, webp};

use crate::output::{Output, hashed};
use crate::svg::{Svg, SvgError, svg};

/// The most pixels that an image of a project has: those of a photograph of 100 megapixels.
const MOST: usize = 100_000_000;
/// The qualities of the files with loss, where a photograph looks as the original one does on a screen.
const AVIF_QUALITY: u8 = 65;
const WEBP_QUALITY: u8 = 80;
/// The longest side of a placeholder.
const BLUR: u32 = 16;
const BLUR_QUALITY: u8 = 40;
/// Changes when the same image would give other bytes, so that no build takes those of a compiler before.
const RECIPE: &str = "image 1";

/// Where the files of other builds are kept, by a key that has all that they depend on.
pub trait Kept: Sync {
    /// The bytes with `key`, if another build left them.
    fn read(&self, key: &str) -> Option<Vec<u8>>;
    /// Leaves `bytes` for other builds. One that cannot be written is made again.
    fn write(&self, key: &str, bytes: &[u8]);
}

/// The formats of the smaller files, in the order that a page offers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// AVIF, which the newest browsers read.
    Avif,
    /// WebP.
    Webp,
}

impl Format {
    const ALL: [Self; 2] = [Self::Avif, Self::Webp];

    /// The end of the name of its files.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Avif => "avif",
            Self::Webp => "webp",
        }
    }
}

/// An image that a program imports. Its smaller files have a name before they are made, so the compiler goes on while
/// other threads make them.
#[derive(Debug)]
pub struct Picture<'a> {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// A small blurred copy, as a `data:` address. An SVG, an animation and an AVIF have none.
    pub blur: Option<String>,
    /// The file of the project.
    pub original: Output,
    /// The smaller files, by format and from the narrowest one. An SVG, an animation and an AVIF have none.
    pub variants: Vec<Variant>,
    source: Option<Drawing<'a>>,
}

/// The same image in another file, which [`Picture::output`] makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    /// The format.
    pub format: Format,
    /// The width in pixels.
    pub width: u32,
    /// The name after `/_a/`. Its hash is that of the image it comes from and of how it is made.
    pub name: String,
}

/// Why an image cannot be in a page (`asset::image`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// Its bytes are of no format that rt reads.
    Unknown,
    /// Its pixels are not right.
    Pixels(Error),
    /// Its SVG is not right.
    Svg(SvgError),
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown => f.write_str("it is not a PNG, JPEG, WebP, GIF, AVIF or SVG image"),
            Self::Pixels(error) => error.fmt(f),
            Self::Svg(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ImageError {}

impl From<Error> for ImageError {
    fn from(error: Error) -> Self {
        Self::Pixels(error)
    }
}

/// What the first bytes of a file say that it is, whatever its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Png,
    Jpeg,
    Webp,
    Gif,
    Avif,
    Svg,
}

fn kind(bytes: &[u8]) -> Option<Kind> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Kind::Png)
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some(Kind::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Some(Kind::Gif)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(Kind::Webp)
    } else if bytes.get(4..8) == Some(b"ftyp") {
        Some(Kind::Avif)
    } else {
        // An SVG begins with a declaration, a comment or its element.
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes).trim_ascii_start();
        text.starts_with(b"<").then_some(Kind::Svg)
    }
}

/// The size of the image with the bytes `bytes`, without its pixels.
///
/// # Errors
///
/// What is wrong with the start of the image.
pub fn size(bytes: &[u8]) -> Result<(u32, u32), ImageError> {
    Ok(match kind(bytes).ok_or(ImageError::Unknown)? {
        Kind::Png => png::size(bytes)?,
        Kind::Jpeg => jpeg::size(bytes)?,
        Kind::Webp => webp::size(bytes)?,
        Kind::Gif => gif::size(bytes)?,
        Kind::Avif => avif::size(bytes)?,
        Kind::Svg => svg(bytes).map(|svg| (svg.width, svg.height)).map_err(ImageError::Svg)?,
    })
}

/// What a page needs of the image `file`, a name without folders, with the bytes `bytes`. `widths` are those that the
/// components of the program ask for; one over the width of the image gives the widest file instead.
///
/// # Errors
///
/// What is wrong with the image.
pub fn picture<'a>(file: &'a str, bytes: &'a [u8], widths: &[u32], kept: &dyn Kept) -> Result<Picture<'a>, ImageError> {
    let kind = kind(bytes).ok_or(ImageError::Unknown)?;
    if kind == Kind::Svg {
        let Svg { width, height, text } = svg(bytes).map_err(ImageError::Svg)?;
        let original = Output::new(file, text.into_bytes());
        return Ok(Picture { width, height, blur: None, original, variants: Vec::new(), source: None });
    }
    let (width, height) = size(bytes)?;
    let original = Output::new(file, bytes.to_vec());
    let mut picture = Picture { width, height, blur: None, original, variants: Vec::new(), source: None };
    let is_whole = match kind {
        Kind::Avif => true,
        Kind::Gif => gif::is_animated(bytes)?,
        Kind::Webp => webp::is_animated(bytes)?,
        _ => false,
    };
    if is_whole {
        return Ok(picture);
    }
    let drawing = Drawing { file, bytes, hash: rt_blake3::hash(bytes), kind, pixels: OnceLock::new() };
    picture.blur = Some(drawing.blur((width, height), kept)?);
    let mut sides: Vec<u32> = widths.iter().map(|side| (*side).clamp(1, width)).collect();
    sides.sort_unstable();
    sides.dedup();
    let each = Format::ALL.iter().flat_map(|format| sides.iter().map(|width| drawing.variant(*format, *width)));
    picture.variants = each.collect();
    picture.source = Some(drawing);
    Ok(picture)
}

impl Picture<'_> {
    /// Makes the file of `variant`, one of this image, or takes the one that another build made.
    ///
    /// # Errors
    ///
    /// When the pixels of the image are not right.
    pub fn output(&self, variant: &Variant, kept: &dyn Kept) -> Result<Output, ImageError> {
        let Some(drawing) = &self.source else { return Err(ImageError::Unknown) };
        let bytes = drawing.once(&recipe(variant.format, variant.width), kept, |image| {
            encoded(&at(image, variant.width, self.width), variant.format, drawing.kind != Kind::Jpeg)
        })?;
        Ok(Output::named(variant.name.clone(), bytes))
    }
}

/// The image of a file whose pixels are read the first time that a build has to make something of them.
#[derive(Debug)]
struct Drawing<'a> {
    file: &'a str,
    bytes: &'a [u8],
    hash: [u8; 32],
    kind: Kind,
    pixels: OnceLock<Result<Image, Error>>,
}

impl Drawing<'_> {
    fn variant(&self, format: Format, width: u32) -> Variant {
        let stem = self.file.rsplit_once('.').map_or(self.file, |(stem, _)| stem);
        let file = format!("{stem}-{width}.{}", format.extension());
        Variant { format, width, name: hashed(&file, &self.source_of(&recipe(format, width))) }
    }

    fn blur(&self, (width, height): (u32, u32), kept: &dyn Kept) -> Result<String, Error> {
        let longest = width.max(height);
        let small = |image: &Image| webp::encode_with_loss(&at(image, BLUR.min(longest), longest), BLUR_QUALITY);
        let bytes = self.once("blur", kept, small)?;
        Ok(format!("data:image/webp;base64,{}", rt_encoding_core::base64(&bytes)))
    }

    /// All that the bytes of `what` depend on.
    fn source_of(&self, what: &str) -> Vec<u8> {
        [RECIPE.as_bytes(), b" ", what.as_bytes(), b" ", &self.hash].concat()
    }

    /// The bytes of `what`, those of another build if it made them.
    fn once(
        &self,
        what: &str,
        kept: &dyn Kept,
        make: impl FnOnce(&Image) -> Result<Vec<u8>, Error>,
    ) -> Result<Vec<u8>, Error> {
        let key = rt_encoding_core::hex(&rt_blake3::hash(&self.source_of(what)));
        if let Some(bytes) = kept.read(&key) {
            return Ok(bytes);
        }
        let image = self.pixels.get_or_init(|| match self.kind {
            Kind::Png => png::decode(self.bytes, MOST),
            Kind::Jpeg => jpeg::decode(self.bytes, MOST),
            Kind::Webp => webp::decode(self.bytes, MOST),
            _ => gif::decode(self.bytes, MOST),
        });
        let bytes = make(image.as_ref().map_err(Clone::clone)?)?;
        kept.write(&key, &bytes);
        Ok(bytes)
    }
}

fn recipe(format: Format, width: u32) -> String {
    format!("{} {width}", format.extension())
}

/// The file of `image`. One `without_loss` in the project, as a drawing or a screenshot is, may be smaller without it.
fn encoded(image: &Image, format: Format, without_loss: bool) -> Result<Vec<u8>, Error> {
    match format {
        Format::Avif => avif::encode(image, AVIF_QUALITY),
        Format::Webp => {
            let near = webp::encode_with_loss(image, WEBP_QUALITY)?;
            let same = if without_loss { Some(webp::encode(image)?) } else { None };
            Ok(same.filter(|same| same.len() <= near.len()).unwrap_or(near))
        }
    }
}

/// `image` where its side `whole` has `part` pixels, with the same shape.
fn at(image: &Image, part: u32, whole: u32) -> Image {
    let side = |side: u32| {
        let scaled = (u64::from(side) * u64::from(part) + u64::from(whole) / 2) / u64::from(whole);
        u32::try_from(scaled).unwrap_or(side)
    };
    rt_image::resized(image, side(image.width()), side(image.height()))
}
