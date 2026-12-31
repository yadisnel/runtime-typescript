//! PNG (ISO/IEC 15948): every kind of colour and depth, with or without interlacing.

use rt_deflate::zlib;

use crate::bytes::Bytes;
use crate::colour::Profile;
use crate::{CHANNELS, Error, Image, checked_area, index};

/// What a PNG begins with.
pub const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
/// The level of compression of what is written.
const LEVEL: u8 = 9;
/// The level of what somebody waits for.
const SOON: u8 = 6;
/// The bytes of the largest profile that is read.
const MOST_PROFILE: u64 = 4 << 20;
/// The bytes of a chunk besides its data: the length, the name and the checksum.
const NAME: usize = 4;
/// The seven passes of an interlaced image: where each one starts and how far apart its pixels are, across and down.
const PASSES: [(u32, u32, u32, u32); 7] =
    [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)];

/// What the first chunk says.
#[derive(Clone, Copy, Debug)]
struct Header {
    width: u32,
    height: u32,
    /// The bits of a sample.
    depth: u8,
    colour: Colour,
    is_interlaced: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Colour {
    Grey,
    Rgb,
    Indexed,
    GreyAlpha,
    Rgba,
}

impl Colour {
    fn of(code: u8, depth: u8) -> Option<Self> {
        let (colour, depths): (Self, &[u8]) = match code {
            0 => (Self::Grey, &[1, 2, 4, 8, 16]),
            2 => (Self::Rgb, &[8, 16]),
            3 => (Self::Indexed, &[1, 2, 4, 8]),
            4 => (Self::GreyAlpha, &[8, 16]),
            6 => (Self::Rgba, &[8, 16]),
            _ => return None,
        };
        depths.contains(&depth).then_some(colour)
    }

    const fn samples(self) -> usize {
        match self {
            Self::Grey | Self::Indexed => 1,
            Self::GreyAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

impl Header {
    fn read(data: &[u8]) -> Result<Self, Error> {
        let mut data = Bytes(data);
        let (width, height) = (u32::from_be_bytes(data.array()?), u32::from_be_bytes(data.array()?));
        let [depth, colour, compression, filter, interlace] = data.array()?;
        let colour = Colour::of(colour, depth).ok_or(Error::invalid("a PNG with an unknown kind of colour"))?;
        if compression != 0 || filter != 0 || interlace > 1 || !data.0.is_empty() {
            return Err(Error::invalid("a PNG with a wrong header"));
        }
        Ok(Self { width, height, depth, colour, is_interlaced: interlace == 1 })
    }

    /// The bits of a pixel.
    const fn bits(self) -> usize {
        self.colour.samples() * self.depth as usize
    }

    /// The bytes of a row of `width` pixels, without that of its filter.
    fn row(self, width: usize) -> usize {
        (width * self.bits()).div_ceil(8)
    }

    /// The parts of the image, one after another in the data: where each one starts, how far apart its pixels are, and
    /// how many it has across and down.
    fn passes(self) -> Vec<Pass> {
        let passes: &[(u32, u32, u32, u32)] = if self.is_interlaced { &PASSES } else { &[(0, 0, 1, 1)] };
        let count = |size: u32, start: u32, step: u32| index(size.saturating_sub(start).div_ceil(step));
        let pass = |&(x, y, across, down): &(u32, u32, u32, u32)| Pass {
            start: (index(x), index(y)),
            step: (index(across), index(down)),
            size: (count(self.width, x, across), count(self.height, y, down)),
        };
        passes.iter().map(pass).filter(|pass| pass.size.0 > 0 && pass.size.1 > 0).collect()
    }
}

struct Pass {
    start: (usize, usize),
    step: (usize, usize),
    size: (usize, usize),
}

/// The size of the PNG `file`, from its first bytes.
///
/// # Errors
///
/// When its header is not right.
pub fn size(file: &[u8]) -> Result<(u32, u32), Error> {
    let mut file = Bytes(file);
    let header = first(&mut file)?;
    Ok((header.width, header.height))
}

fn first(file: &mut Bytes<'_>) -> Result<Header, Error> {
    if file.array()? != SIGNATURE {
        return Err(Error::invalid("this is no PNG"));
    }
    let (name, data) = chunk(file)?;
    if name == *b"IHDR" { Header::read(data) } else { Err(Error::invalid("a PNG without its header")) }
}

/// The next chunk: its name and its data.
fn chunk<'a>(file: &mut Bytes<'a>) -> Result<([u8; NAME], &'a [u8]), Error> {
    let length = index(u32::from_be_bytes(file.array()?));
    let whole = file.take(length.checked_add(NAME).ok_or(Error::Truncated)?)?;
    let checksum = u32::from_be_bytes(file.array()?);
    let (name, data) = whole.split_first_chunk().ok_or(Error::Truncated)?;
    if rt_hash::crc32(whole) == checksum {
        Ok((*name, data))
    } else {
        Err(Error::invalid("a PNG with a wrong checksum"))
    }
}

/// The colours of an image besides its data.
#[derive(Default)]
struct Extra {
    palette: Vec<u8>,
    /// The alpha of each colour of the palette, or the samples of the one that is not seen.
    clear: Vec<u8>,
    /// How the colours become those of sRGB.
    profile: Option<Profile>,
}

/// The pixels of the PNG `file`, which may have at most `most`.
///
/// # Errors
///
/// When it breaks a rule of the format or is larger.
pub fn decode(file: &[u8], most: usize) -> Result<Image, Error> {
    let mut file = Bytes(file);
    let header = first(&mut file)?;
    let area = checked_area(header.width, header.height, most)?;
    let mut extra = Extra::default();
    let mut packed = Vec::new();
    loop {
        let (name, data) = chunk(&mut file)?;
        match &name {
            b"PLTE" => extra.palette = data.to_vec(),
            b"tRNS" => extra.clear = data.to_vec(),
            b"iCCP" => extra.profile = profile(data),
            b"IDAT" => packed.extend_from_slice(data),
            b"IEND" => break,
            // A chunk whose name begins in upper case changes what the others mean.
            [first, ..] if first.is_ascii_uppercase() => return Err(Error::invalid("a PNG with an unknown chunk")),
            _ => {}
        }
    }
    if header.colour == Colour::Indexed && (extra.palette.is_empty() || !extra.palette.len().is_multiple_of(3)) {
        return Err(Error::invalid("a PNG without its palette"));
    }
    let passes = header.passes();
    let length = passes.iter().map(|pass| (header.row(pass.size.0) + 1) * pass.size.1).sum();
    let data = unpacked(&packed, length)?;
    let mut pixels = vec![0; area * CHANNELS];
    let mut rest = data.as_slice();
    for pass in &passes {
        let (own, after) = rest.split_at((header.row(pass.size.0) + 1) * pass.size.1);
        draw(&header, pass, own, &extra, &mut pixels)?;
        rest = after;
    }
    if let Some(profile) = &extra.profile {
        profile.apply(&mut pixels);
    }
    Image::new(header.width, header.height, pixels).ok_or(Error::Truncated)
}

/// The profile of the chunk `data`: its name, a zero, the number of the compression and the profile.
fn profile(data: &[u8]) -> Option<Profile> {
    let name = data.iter().position(|byte| *byte == 0)?;
    let packed = data.get(name + 1..)?.strip_prefix(&[0])?;
    let mut icc = Vec::new();
    zlib::ZlibDecoder::with_limit(MOST_PROFILE).feed(packed, &mut icc).ok()?;
    Profile::of(&icc)
}

fn unpacked(packed: &[u8], length: usize) -> Result<Vec<u8>, Error> {
    let mut data = Vec::new();
    let mut decoder = zlib::ZlibDecoder::with_limit(length as u64);
    decoder.feed(packed, &mut data).map_err(|_| Error::invalid("a PNG whose data is not right"))?;
    if data.len() == length { Ok(data) } else { Err(Error::Truncated) }
}

/// Puts in `pixels` those of `pass`, whose rows are `data`.
fn draw(header: &Header, pass: &Pass, data: &[u8], extra: &Extra, pixels: &mut [u8]) -> Result<(), Error> {
    let length = header.row(pass.size.0);
    let apart = header.bits().div_ceil(8);
    let mut above = vec![0; length];
    for (y, row) in data.chunks_exact(length + 1).enumerate() {
        let mut row = row.to_vec();
        let filter = row.remove(0);
        unfilter(filter, &mut row, &above, apart)?;
        for x in 0..pass.size.0 {
            let (left, top) = (pass.start.0 + x * pass.step.0, pass.start.1 + y * pass.step.1);
            let at = (top * index(header.width) + left) * CHANNELS;
            pixels[at..at + CHANNELS].copy_from_slice(&pixel(header, &row, x, extra)?);
        }
        above = row;
    }
    Ok(())
}

/// Gives a row its bytes back from those `apart` before and those of the row `above`.
fn unfilter(filter: u8, row: &mut [u8], above: &[u8], apart: usize) -> Result<(), Error> {
    for place in 0..row.len() {
        let before = place.checked_sub(apart);
        let left = before.map_or(0, |before| row[before]);
        let corner = before.map_or(0, |before| above[before]);
        let guess = match filter {
            0 => 0,
            1 => left,
            2 => above[place],
            3 => left.midpoint(above[place]),
            4 => paeth(left, above[place], corner),
            _ => return Err(Error::invalid("a PNG with an unknown filter")),
        };
        row[place] = row[place].wrapping_add(guess);
    }
    Ok(())
}

/// The nearest of the three to `left + up - corner`.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(corner));
    let far = |value: i16| (a + b - c - value).abs();
    if far(a) <= far(b) && far(a) <= far(c) {
        left
    } else if far(b) <= far(c) {
        up
    } else {
        corner
    }
}

/// The pixel `place` of a row.
fn pixel(header: &Header, row: &[u8], place: usize, extra: &Extra) -> Result<[u8; CHANNELS], Error> {
    let samples = header.colour.samples();
    let mut raw = [0_u16; CHANNELS];
    for (channel, sample) in raw.iter_mut().take(samples).enumerate() {
        *sample = self::sample(row, place * samples + channel, header.depth);
    }
    if header.colour == Colour::Indexed {
        let at = usize::from(raw[0]);
        let colour = extra
            .palette
            .get(at * 3..at * 3 + 3)
            .ok_or(Error::invalid("a PNG with a colour that its palette has not"))?;
        return Ok([colour[0], colour[1], colour[2], extra.clear.get(at).copied().unwrap_or(u8::MAX)]);
    }
    let is_clear = extra.clear.len() == samples * 2
        && extra.clear.as_chunks().0.iter().zip(raw).all(|(pair, sample)| u16::from_be_bytes(*pair) == sample);
    let [a, b, c, d] = raw.map(|sample| eight_bits(sample, header.depth));
    let seen = if is_clear { 0 } else { u8::MAX };
    Ok(match header.colour {
        Colour::Rgb => [a, b, c, seen],
        Colour::Rgba => [a, b, c, d],
        Colour::GreyAlpha => [a, a, a, b],
        Colour::Grey | Colour::Indexed => [a, a, a, seen],
    })
}

/// The sample `place` of a row whose samples have `depth` bits.
fn sample(row: &[u8], place: usize, depth: u8) -> u16 {
    match depth {
        16 => u16::from_be_bytes([row[place * 2], row[place * 2 + 1]]),
        8 => u16::from(row[place]),
        _ => {
            let per_byte = usize::from(8 / depth);
            let shift = (per_byte - 1 - place % per_byte) * usize::from(depth);
            u16::from(row[place / per_byte] >> shift) & ((1 << depth) - 1)
        }
    }
}

/// `sample`, of `depth` bits, as one of 8.
fn eight_bits(sample: u16, depth: u8) -> u8 {
    let most = (1_u32 << depth) - 1;
    let value = (u32::from(sample) * u32::from(u8::MAX) + most / 2) / most;
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// The PNG of `image`: without alpha when no pixel needs it, and each row with the filter that leaves the least.
#[must_use]
pub fn encode(image: &Image) -> Vec<u8> {
    let samples = samples(image);
    file(image, samples, &zlib::compress(&rows(image, samples, true), LEVEL))
}

/// The PNG of an image that somebody waits for, in about a tenth of the time of [`encode`]. It is the smaller one of that
/// with filters and that without them, which is often the one of an image with a few colours or a gradient.
#[must_use]
pub fn encode_soon(image: &Image) -> Vec<u8> {
    let samples = samples(image);
    let [filtered, plain] = [true, false].map(|has_filters| zlib::compress(&rows(image, samples, has_filters), SOON));
    file(image, samples, if plain.len() < filtered.len() { &plain } else { &filtered })
}

/// The bytes of a pixel in the file.
fn samples(image: &Image) -> usize {
    if image.is_opaque() { 3 } else { CHANNELS }
}

/// The rows of `image`, each after the number of its filter.
fn rows(image: &Image, samples: usize, has_filters: bool) -> Vec<u8> {
    let length = index(image.width) * samples;
    let mut data = Vec::with_capacity((length + 1) * index(image.height));
    let (mut row, mut above) = (Vec::with_capacity(length), vec![0; length]);
    let mut tried = [const { Vec::new() }; FILTERS.len()];
    for pixels in image.pixels.chunks_exact(index(image.width) * CHANNELS) {
        row.clear();
        if samples == CHANNELS {
            row.extend_from_slice(pixels);
        } else {
            row.extend(pixels.as_chunks::<CHANNELS>().0.iter().flat_map(|[red, green, blue, _]| [*red, *green, *blue]));
        }
        if has_filters {
            data.extend_from_slice(filtered(&row, &above, samples, &mut tried));
        } else {
            data.push(0);
            data.extend_from_slice(&row);
        }
        std::mem::swap(&mut row, &mut above);
    }
    data
}

/// The file whose compressed rows are `data`.
fn file(image: &Image, samples: usize, data: &[u8]) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    let mut header = [image.width.to_be_bytes(), image.height.to_be_bytes()].concat();
    header.extend([8, if samples == 3 { 2 } else { 6 }, 0, 0, 0]);
    write_chunk(&mut out, *b"IHDR", &header);
    write_chunk(&mut out, *b"IDAT", data);
    write_chunk(&mut out, *b"IEND", &[]);
    out
}

/// Writes a row, with the one above and the bytes of a pixel, after a filter.
type Filter = fn(&[u8], &[u8], usize, &mut Vec<u8>);

/// What each filter guesses of a byte from the one at its left, the one above and the one above at its left. The place of
/// a filter is its number.
const FILTERS: [Filter; 5] = [
    |row, above, apart, out| guessed(row, above, apart, out, |_, _, _| 0),
    |row, above, apart, out| guessed(row, above, apart, out, |left, _, _| left),
    |row, above, apart, out| guessed(row, above, apart, out, |_, up, _| up),
    |row, above, apart, out| guessed(row, above, apart, out, |left, up, _| left.midpoint(up)),
    |row, above, apart, out| guessed(row, above, apart, out, paeth),
];

/// Writes what `row` has over the guess of each byte, whose pixels are `apart` bytes. Every slice is as long as the others,
/// so that the compiler takes many bytes at once.
fn guessed(row: &[u8], above: &[u8], apart: usize, out: &mut Vec<u8>, guess: impl Fn(u8, u8, u8) -> u8) {
    let (first, rest) = row.split_at(apart);
    let (first_up, up) = above.split_at(apart);
    out.extend(first.iter().zip(first_up).map(|(byte, up)| byte.wrapping_sub(guess(0, *up, 0))));
    let around = row.iter().zip(up).zip(above);
    out.extend(
        rest.iter().zip(around).map(|(byte, ((left, up), corner))| byte.wrapping_sub(guess(*left, *up, *corner))),
    );
}

/// The bytes of a filtered row, taken as signed, without their signs and added up.
fn weight(bytes: &[u8]) -> u32 {
    bytes.iter().map(|byte| u32::from(byte.cast_signed().unsigned_abs())).sum()
}

/// `row` after the filter whose bytes weigh the least, and before it the number of that filter. `tried` has the room of
/// each one.
fn filtered<'t>(row: &[u8], above: &[u8], apart: usize, tried: &'t mut [Vec<u8>; FILTERS.len()]) -> &'t [u8] {
    let mut best = (0, u32::MAX);
    for (place, ((filter, out), number)) in FILTERS.iter().zip(&mut *tried).zip(0..).enumerate() {
        out.clear();
        out.push(number);
        filter(row, above, apart, out);
        let weight = weight(&out[1..]);
        if weight < best.1 {
            best = (place, weight);
        }
    }
    &tried[best.0]
}

fn write_chunk(out: &mut Vec<u8>, name: [u8; NAME], data: &[u8]) {
    // An image that the program takes has less than 4 GiB of data.
    out.extend(u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
    let start = out.len();
    out.extend(name);
    out.extend(data);
    let checksum = rt_hash::crc32(&out[start..]);
    out.extend(checksum.to_be_bytes());
}
