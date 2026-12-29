//! AVIF: its size, and the files that it writes. Nothing here reads its pixels (D-085).

use rt_avif::{FASTEST, Options};

use crate::bytes::Bytes;
use crate::{Error, Image};

/// The best quality of a file.
pub const BEST: u8 = rt_avif::BEST_QUALITY;
/// How fast the encoder goes, up to [`FASTEST`]. Two photographs of 512 pixels take a third less time than with 4, for
/// files 0.4 % larger.
const SPEED: u8 = 6;
const _: () = assert!(SPEED <= FASTEST);
/// The bits of a property that say which one it is, when it has one byte and when it has two.
const PROPERTY: (u8, u16) = (0x7F, 0x7FFF);

/// The file of `image` at `quality`, from 1 to [`BEST`].
///
/// # Errors
///
/// When it has more than 65,535 pixels on a side.
pub fn encode(image: &Image, quality: u8) -> Result<Vec<u8>, Error> {
    let options = Options { quality, speed: SPEED };
    rt_avif::encode(image.pixels(), image.width(), image.height(), options).map_err(|_| Error::TooLarge)
}

/// The size with which the AVIF `file` is shown.
///
/// # Errors
///
/// When its boxes are not right.
pub fn size(file: &[u8]) -> Result<(u32, u32), Error> {
    if !boxes(file).next().is_some_and(|first| first.is_ok_and(|(name, _)| name == *b"ftyp")) {
        return Err(Error::invalid("not an AVIF"));
    }
    let meta = after_version(inside(file, *b"meta")?)?;
    let main = primary(inside(meta, *b"pitm")?)?;
    let properties = inside(meta, *b"iprp")?;
    let shared = boxes(inside(properties, *b"ipco")?).collect::<Result<Vec<_>, _>>()?;
    let mut size = None;
    let mut turned = false;
    for index in owned(inside(properties, *b"ipma")?, main)? {
        let Some((name, mut data)) = index.checked_sub(1).and_then(|at| shared.get(at)).copied() else { continue };
        match &name {
            b"ispe" => {
                data = after_version(data)?;
                let mut bytes = Bytes(data);
                size = Some((u32::from_be_bytes(bytes.array()?), u32::from_be_bytes(bytes.array()?)));
            }
            // A quarter of a turn, or three.
            b"irot" => turned = Bytes(data).byte()? & 1 == 1,
            _ => {}
        }
    }
    match size {
        Some((0, _) | (_, 0)) => Err(Error::invalid("an image without pixels")),
        Some((width, height)) if turned => Ok((height, width)),
        Some(size) => Ok(size),
        None => Err(Error::invalid("an AVIF without a size")),
    }
}

type Part<'a> = ([u8; 4], &'a [u8]);

/// The boxes of `bytes`, with their names and what is in them.
fn boxes(bytes: &[u8]) -> impl Iterator<Item = Result<Part<'_>, Error>> {
    let mut rest = Bytes(bytes);
    let mut broken = false;
    std::iter::from_fn(move || {
        if broken || rest.0.is_empty() {
            return None;
        }
        let part = part(&mut rest);
        broken = part.is_err();
        Some(part)
    })
}

/// The next box of `bytes`.
fn part<'a>(bytes: &mut Bytes<'a>) -> Result<Part<'a>, Error> {
    let size = u32::from_be_bytes(bytes.array()?);
    let name = bytes.array()?;
    let length = match size {
        // It goes on to the end.
        0 => bytes.0.len(),
        1 => {
            let long = u64::from_be_bytes(bytes.array()?);
            let long = long.checked_sub(16).ok_or(Error::invalid("a box smaller than its header"))?;
            usize::try_from(long).map_err(|_| Error::Truncated)?
        }
        _ => size.checked_sub(8).ok_or(Error::invalid("a box smaller than its header"))? as usize,
    };
    Ok((name, bytes.take(length)?))
}

/// What the box `name` of `bytes` has.
fn inside(bytes: &[u8], name: [u8; 4]) -> Result<&[u8], Error> {
    for part in boxes(bytes) {
        let (this, data) = part?;
        if this == name {
            return Ok(data);
        }
    }
    Err(Error::invalid("an AVIF without one of its boxes"))
}

/// What a box has after its version and its flags.
fn after_version(bytes: &[u8]) -> Result<&[u8], Error> {
    bytes.get(4..).ok_or(Error::Truncated)
}

/// The number of the image that the file shows.
fn primary(bytes: &[u8]) -> Result<u32, Error> {
    let mut bytes = Bytes(bytes);
    let [version, ..] = bytes.array::<4>()?;
    number(&mut bytes, version > 0)
}

/// A number of two bytes, or of four when it is `long`.
fn number(bytes: &mut Bytes<'_>, long: bool) -> Result<u32, Error> {
    if long { bytes.array().map(u32::from_be_bytes) } else { bytes.array().map(|two| u16::from_be_bytes(two).into()) }
}

/// The places, from one, of the properties that the image `item` has.
fn owned(bytes: &[u8], item: u32) -> Result<Vec<usize>, Error> {
    let mut bytes = Bytes(bytes);
    let [version, _, _, flags] = bytes.array()?;
    let wide = flags & 1 == 1;
    for _ in 0..u32::from_be_bytes(bytes.array()?) {
        let this = number(&mut bytes, version > 0)?;
        let count = bytes.byte()?;
        let mut places = Vec::new();
        for _ in 0..count {
            places.push(if wide {
                usize::from(u16::from_be_bytes(bytes.array()?) & PROPERTY.1)
            } else {
                usize::from(bytes.byte()? & PROPERTY.0)
            });
        }
        if this == item {
            return Ok(places);
        }
    }
    Err(Error::invalid("an AVIF whose image has no properties"))
}
