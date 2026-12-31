//! JPEG: its size and its pixels, as a viewer shows them.

pub use rt_jpeg::BEST;
use rt_jpeg::{Decoder, ImageInfo, PixelFormat};

use crate::colour::Profile;
use crate::{CHANNELS, Error, Image, checked_area, index};

/// What a JPEG begins with.
pub const SIGNATURE: [u8; 3] = [0xff, 0xd8, 0xff];
/// The tag of Exif that says how the camera was held.
const ORIENTATION: u16 = 0x0112;
/// The bytes of an entry of a directory of Exif.
const ENTRY: usize = 12;

/// How the pixels of the file are turned to see them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turn {
    /// The rows of the file are the columns of the image.
    swaps: bool,
    /// The first column of the image is the last one of the file, or the last row when they swap.
    from_right: bool,
    from_bottom: bool,
}

/// The size that the JPEG `file` is shown with.
///
/// # Errors
///
/// When its header is not right.
pub fn size(file: &[u8]) -> Result<(u32, u32), Error> {
    let (decoder, info) = opened(file)?;
    let size = (info.width.into(), info.height.into());
    Ok(if turn(decoder.exif_data()).swaps { (size.1, size.0) } else { size })
}

/// The pixels of the JPEG `file`, turned as its Exif says, when they are at most `most`.
///
/// # Errors
///
/// When it is cut, breaks a rule of the format or has more pixels.
pub fn decode(file: &[u8], most: usize) -> Result<Image, Error> {
    let (mut decoder, info) = opened(file)?;
    let (width, height) = (info.width.into(), info.height.into());
    checked_area(width, height, most)?;
    let samples = decoder.decode().map_err(refused)?;
    let mut pixels = pixels(info.pixel_format, &samples);
    if let Some(profile) = decoder.icc_profile().and_then(|icc| Profile::of(&icc)) {
        profile.apply(pixels.as_flattened_mut());
    }
    let turn = turn(decoder.exif_data());
    if turn == Turn::default() {
        return Image::new(width, height, pixels.into_flattened()).ok_or(Error::Truncated);
    }
    let (columns, rows) = (usize::from(info.width), usize::from(info.height));
    let (across, down) = if turn.swaps { (rows, columns) } else { (columns, rows) };
    let mut turned = Vec::with_capacity(pixels.len());
    for y in 0..down {
        turned.extend((0..across).map(|x| {
            let (column, row) = if turn.swaps { (y, x) } else { (x, y) };
            let column = if turn.from_right { columns - 1 - column } else { column };
            let row = if turn.from_bottom { rows - 1 - row } else { row };
            pixels[row * columns + column]
        }));
    }
    let (width, height) = if turn.swaps { (height, width) } else { (width, height) };
    Image::new(width, height, turned.into_flattened()).ok_or(Error::Truncated)
}

/// A JPEG that looks like `image`, from the smallest file with a `quality` of 1 to the nearest one with [`BEST`]. The format
/// has no alpha, so what is behind the image is white.
///
/// # Errors
///
/// When a side is longer than the format takes.
pub fn encode(image: &Image, quality: u8) -> Result<Vec<u8>, Error> {
    let side = |value: u32| u16::try_from(value).map_err(|_| Error::TooLarge);
    let (width, height) = (side(image.width())?, side(image.height())?);
    let over_white = |&[red, green, blue, alpha]: &[u8; CHANNELS]| {
        [red, green, blue].map(|value| {
            let (most, alpha) = (u16::from(u8::MAX), u16::from(alpha));
            let sum = u16::from(value) * alpha + most * (most - alpha);
            ((sum + most / 2) / most).to_le_bytes()[0]
        })
    };
    let pixels: Vec<[u8; 3]> = image.pixels().as_chunks().0.iter().map(over_white).collect();
    rt_jpeg::encode(&pixels, width, height, quality).ok_or(Error::Truncated)
}

fn opened(file: &[u8]) -> Result<(Decoder<&[u8]>, ImageInfo), Error> {
    let mut decoder = Decoder::new(file);
    decoder.read_info().map_err(refused)?;
    let info = decoder.info().ok_or(Error::Truncated)?;
    Ok((decoder, info))
}

fn refused(error: rt_jpeg::Error) -> Error {
    match error {
        rt_jpeg::Error::Io(_) => Error::Truncated,
        rt_jpeg::Error::Format(what) => Error::Invalid(what.into()),
        rt_jpeg::Error::Unsupported(what) => {
            Error::Invalid(format!("a JPEG of a kind that is not read: {what:?}").into())
        }
    }
}

/// The samples of a JPEG as red, green, blue and alpha.
fn pixels(format: PixelFormat, samples: &[u8]) -> Vec<[u8; CHANNELS]> {
    match format {
        PixelFormat::L8 => samples.iter().map(|&grey| [grey, grey, grey, u8::MAX]).collect(),
        PixelFormat::RGB24 => {
            samples.as_chunks::<3>().0.iter().map(|&[red, green, blue]| [red, green, blue, u8::MAX]).collect()
        }
        PixelFormat::CMYK32 => {
            let inks = samples.as_chunks::<4>().0.iter();
            inks.map(|&[cyan, magenta, yellow, black]| {
                [light(cyan, black), light(magenta, black), light(yellow, black), u8::MAX]
            })
            .collect()
        }
    }
}

/// The light that an ink and the black over it let through.
fn light(ink: u8, black: u8) -> u8 {
    let most = u16::from(u8::MAX);
    let product = (most - u16::from(ink)) * (most - u16::from(black));
    ((product + most / 2) / most).to_le_bytes()[0]
}

/// How the `exif` of a file says that it is turned. One that is not right turns nothing, as in the browsers.
fn turn(exif: Option<&[u8]>) -> Turn {
    let (swaps, from_right, from_bottom) = match exif.and_then(orientation) {
        Some(2) => (false, true, false),
        Some(3) => (false, true, true),
        Some(4) => (false, false, true),
        Some(5) => (true, false, false),
        Some(6) => (true, false, true),
        Some(7) => (true, true, true),
        Some(8) => (true, true, false),
        _ => (false, false, false),
    };
    Turn { swaps, from_right, from_bottom }
}

/// The orientation in the first directory of `exif`.
fn orientation(exif: &[u8]) -> Option<u16> {
    let is_little = match exif.first_chunk()? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let short = |at: usize| {
        let bytes = *exif.get(at..)?.first_chunk()?;
        Some(if is_little { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) })
    };
    let offset = *exif.get(4..)?.first_chunk()?;
    let directory = index(if is_little { u32::from_le_bytes(offset) } else { u32::from_be_bytes(offset) });
    let entries = usize::from(short(directory)?);
    let first = directory.checked_add(2)?;
    let entry = (0..entries).map(|entry| first + entry * ENTRY).find(|&at| short(at) == Some(ORIENTATION))?;
    // After the tag come the type, in two bytes, and how many values there are, in four.
    short(entry + 8)
}
