//! WebP: its size, whether it moves, its first frame, and the files that it writes.

use std::io::Cursor;

use rt_webp::{ColorType, DecodingError, EncoderParams, EncodingError, WebPDecoder, WebPEncoder};

use crate::colour::Profile;
use crate::{CHANNELS, Error, Image, checked_area};

/// The best quality of a file with loss.
pub const BEST: u8 = 100;

/// The size of the WebP `file`.
///
/// # Errors
///
/// When its header is not right.
pub fn size(file: &[u8]) -> Result<(u32, u32), Error> {
    Ok(opened(file)?.dimensions())
}

/// Whether the WebP `file` has more than one frame.
///
/// # Errors
///
/// When its header is not right.
pub fn is_animated(file: &[u8]) -> Result<bool, Error> {
    let decoder = opened(file)?;
    Ok(decoder.is_animated() && decoder.num_frames() > 1)
}

/// The first frame of the WebP `file`, when its pixels are at most `most`.
///
/// # Errors
///
/// When it is cut, breaks a rule of the format or has more pixels.
pub fn decode(file: &[u8], most: usize) -> Result<Image, Error> {
    let mut decoder = opened(file)?;
    let (width, height) = decoder.dimensions();
    let area = checked_area(width, height, most)?;
    let has_alpha = decoder.has_alpha();
    let mut samples = vec![0; area * if has_alpha { CHANNELS } else { CHANNELS - 1 }];
    decoder.read_image(&mut samples).map_err(refused)?;
    let mut pixels = if has_alpha {
        samples
    } else {
        samples.as_chunks::<3>().0.iter().flat_map(|&[red, green, blue]| [red, green, blue, u8::MAX]).collect()
    };
    // One that cannot be read is no reason to have no image.
    if let Some(profile) = decoder.icc_profile().ok().flatten().and_then(|icc| Profile::of(&icc)) {
        profile.apply(&mut pixels);
    }
    Image::new(width, height, pixels).ok_or(Error::Truncated)
}

/// A WebP with every pixel of `image`.
///
/// # Errors
///
/// When a side is longer than the format takes.
pub fn encode(image: &Image) -> Result<Vec<u8>, Error> {
    written(image, EncoderParams::default())
}

/// A WebP that looks like `image`, from the smallest file with a `quality` of 0 to the nearest one with [`BEST`]. The
/// alpha loses nothing.
///
/// # Errors
///
/// When a side is longer than the format takes.
pub fn encode_with_loss(image: &Image, quality: u8) -> Result<Vec<u8>, Error> {
    let mut params = EncoderParams::default();
    params.use_lossy = true;
    params.lossy_quality = quality.min(BEST);
    written(image, params)
}

fn written(image: &Image, params: EncoderParams) -> Result<Vec<u8>, Error> {
    let mut file = Vec::new();
    let mut encoder = WebPEncoder::new(&mut file);
    encoder.set_params(params);
    let (width, height) = (image.width(), image.height());
    let done = if image.is_opaque() {
        let pixels = image.pixels().as_chunks::<CHANNELS>().0.iter();
        let colours = pixels.flat_map(|&[red, green, blue, _]| [red, green, blue]).collect::<Vec<u8>>();
        encoder.encode(&colours, width, height, ColorType::Rgb8)
    } else {
        encoder.encode(image.pixels(), width, height, ColorType::Rgba8)
    };
    match done {
        Ok(()) => Ok(file),
        Err(EncodingError::InvalidDimensions) => Err(Error::TooLarge),
        Err(error) => Err(Error::Invalid(error.to_string().into())),
    }
}

fn opened(file: &[u8]) -> Result<WebPDecoder<Cursor<&[u8]>>, Error> {
    WebPDecoder::new(Cursor::new(file)).map_err(refused)
}

fn refused(error: DecodingError) -> Error {
    match error {
        DecodingError::IoError(_) => Error::Truncated,
        DecodingError::ImageTooLarge | DecodingError::MemoryLimitExceeded => Error::TooLarge,
        error => Error::Invalid(error.to_string().into()),
    }
}
