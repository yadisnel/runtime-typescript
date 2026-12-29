//! GIF (87a and 89a): its size, whether it moves, and its first frame.

use crate::bytes::Bytes;
use crate::{CHANNELS, Error, Image, checked_area};

/// What a GIF begins with: one of these.
pub const SIGNATURES: [[u8; 6]; 2] = [*b"GIF87a", *b"GIF89a"];
/// The block of an image.
const IMAGE: u8 = b',';
/// The block of an extension.
const EXTENSION: u8 = b'!';
/// The end of the file.
const END: u8 = b';';
/// The extension that says how a frame is drawn.
const CONTROL: u8 = 0xf9;
/// The most bits that a code has.
const LONGEST: u32 = 12;
/// Where each pass of an interlaced frame starts and how far apart its rows are.
const PASSES: [(usize, usize); 4] = [(0, 8), (4, 8), (2, 4), (1, 2)];

/// A GIF after its header.
struct Screen<'a> {
    width: u16,
    height: u16,
    palette: Option<&'a [u8]>,
}

/// A frame, with its data still packed.
struct Frame<'a> {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    palette: Option<&'a [u8]>,
    is_interlaced: bool,
    /// The bits of a colour.
    bits: u8,
    data: Vec<u8>,
}

/// The size of the GIF `file`.
///
/// # Errors
///
/// When its header is not right.
pub fn size(file: &[u8]) -> Result<(u32, u32), Error> {
    let screen = screen(&mut Bytes(file))?;
    Ok((screen.width.into(), screen.height.into()))
}

/// Whether the GIF `file` has more than one frame.
///
/// # Errors
///
/// When it breaks a rule of the format before the second one.
pub fn is_animated(file: &[u8]) -> Result<bool, Error> {
    let mut file = Bytes(file);
    screen(&mut file)?;
    Ok(next_frame(&mut file)?.is_some() && next_frame(&mut file)?.is_some())
}

/// The pixels of the first frame of the GIF `file`, which may have at most `most`.
///
/// # Errors
///
/// When it breaks a rule of the format or is larger.
pub fn decode(file: &[u8], most: usize) -> Result<Image, Error> {
    let mut file = Bytes(file);
    let screen = screen(&mut file)?;
    let area = checked_area(screen.width.into(), screen.height.into(), most)?;
    let (frame, clear) = next_frame(&mut file)?.ok_or(Error::Invalid("a GIF without frames"))?;
    let palette = frame.palette.or(screen.palette).ok_or(Error::Invalid("a GIF without colours"))?;
    let (across, down) = (usize::from(screen.width), usize::from(screen.height));
    if frame.left + frame.width > across || frame.top + frame.height > down {
        return Err(Error::Invalid("a GIF with a frame out of its screen"));
    }
    let colours = unpacked(&frame)?;
    let mut pixels = vec![0; area * CHANNELS];
    for (row, y) in colours.chunks_exact(frame.width).zip(rows(&frame)) {
        for (x, colour) in row.iter().enumerate() {
            let at = usize::from(*colour) * 3;
            let known = palette.get(at..at + 3).filter(|_| clear != Some(*colour));
            if let Some(known) = known {
                let place = ((frame.top + y) * across + frame.left + x) * CHANNELS;
                pixels[place..place + 3].copy_from_slice(known);
                pixels[place + 3] = u8::MAX;
            }
        }
    }
    Image::new(screen.width.into(), screen.height.into(), pixels).ok_or(Error::Truncated)
}

fn screen<'a>(file: &mut Bytes<'a>) -> Result<Screen<'a>, Error> {
    if !SIGNATURES.contains(&file.array()?) {
        return Err(Error::Invalid("this is no GIF"));
    }
    let (width, height) = (u16::from_le_bytes(file.array()?), u16::from_le_bytes(file.array()?));
    let [flags, _, _] = file.array()?;
    Ok(Screen { width, height, palette: palette(file, flags)? })
}

/// The palette that `flags` announces.
fn palette<'a>(file: &mut Bytes<'a>, flags: u8) -> Result<Option<&'a [u8]>, Error> {
    if flags & 0x80 == 0 { Ok(None) } else { file.take(3 << ((flags & 7) + 1)).map(Some) }
}

/// The next frame, with the colour that is not seen in it.
fn next_frame<'a>(file: &mut Bytes<'a>) -> Result<Option<(Frame<'a>, Option<u8>)>, Error> {
    let mut clear = None;
    loop {
        match file.byte()? {
            END => return Ok(None),
            IMAGE => return Ok(Some((frame(file)?, clear))),
            EXTENSION => {
                let is_control = file.byte()? == CONTROL;
                let data = blocks(file)?;
                if let [flags, _, _, colour, ..] = data[..]
                    && is_control
                {
                    clear = (flags & 1 == 1).then_some(colour);
                }
            }
            _ => return Err(Error::Invalid("a GIF with an unknown block")),
        }
    }
}

fn frame<'a>(file: &mut Bytes<'a>) -> Result<Frame<'a>, Error> {
    let mut number = || file.array().map(|bytes| usize::from(u16::from_le_bytes(bytes)));
    let (left, top, width, height) = (number()?, number()?, number()?, number()?);
    let flags = file.byte()?;
    let palette = palette(file, flags)?;
    let bits = file.byte()?;
    if width == 0 || height == 0 || !(1..=8).contains(&bits) {
        return Err(Error::Invalid("a GIF with a wrong frame"));
    }
    Ok(Frame { left, top, width, height, palette, is_interlaced: flags & 0x40 != 0, bits, data: blocks(file)? })
}

/// The bytes of the blocks up to the empty one.
fn blocks(file: &mut Bytes<'_>) -> Result<Vec<u8>, Error> {
    let mut data = Vec::new();
    loop {
        let length = file.byte()?;
        if length == 0 {
            return Ok(data);
        }
        data.extend_from_slice(file.take(length.into())?);
    }
}

/// The rows of a frame in the order of its data.
fn rows(frame: &Frame<'_>) -> Vec<usize> {
    let passes: &[(usize, usize)] = if frame.is_interlaced { &PASSES } else { &[(0, 1)] };
    passes.iter().flat_map(|(start, step)| (*start..frame.height).step_by(*step)).collect()
}

/// The colours of a frame (LZW with codes of variable length). As browsers do, what is missing at the end is colour 0.
fn unpacked(frame: &Frame<'_>) -> Result<Vec<u8>, Error> {
    let length = frame.width * frame.height;
    let reset = 1_usize << frame.bits;
    let mut out: Vec<u8> = Vec::with_capacity(length);
    // Where the text of each code is in `out`, for those that are not a colour alone.
    let mut known: Vec<(usize, usize)> = Vec::new();
    let mut before: Option<(usize, usize)> = None;
    let mut codes = Codes { data: &frame.data, held: 0, count: 0 };
    let mut bits = u32::from(frame.bits) + 1;
    while out.len() < length
        && let Some(code) = codes.next(bits)
        && code != reset + 1
    {
        if code == reset {
            known.clear();
            before = None;
            bits = u32::from(frame.bits) + 1;
            continue;
        }
        let start = out.len();
        // The text of the code before and the first colour of this one are a new text, which may be this one.
        let may_grow = reset + 2 + known.len() < 1 << LONGEST;
        if let Some((place, count)) = before.filter(|_| may_grow) {
            known.push((place, count + 1));
        }
        if code < reset {
            out.push(u8::try_from(code).unwrap_or_default());
        } else {
            let (place, count) = *known.get(code - reset - 2).ok_or(Error::Invalid("a GIF whose data is not right"))?;
            for at in place..place + count {
                out.push(out[at]);
            }
        }
        before = Some((start, out.len() - start));
        // The next text is known after the next code, and takes the first number free now.
        let next = reset + 2 + known.len() + 1;
        while next > 1 << bits && bits < LONGEST {
            bits += 1;
        }
    }
    out.resize(length, 0);
    Ok(out)
}

/// The codes of some data, from the lowest bit of each byte.
struct Codes<'a> {
    data: &'a [u8],
    held: usize,
    count: u32,
}

impl Codes<'_> {
    fn next(&mut self, bits: u32) -> Option<usize> {
        while self.count < bits {
            let (byte, rest) = self.data.split_first()?;
            self.held |= usize::from(*byte) << self.count;
            self.count += 8;
            self.data = rest;
        }
        let code = self.held & ((1 << bits) - 1);
        self.held >>= bits;
        self.count -= bits;
        Some(code)
    }
}
