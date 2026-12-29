//! The sequential process of ITU T.81, with samples of 8 bits and the tables of its annex K.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::tables::{AC_COLOUR, AC_LIGHT, Codes, DC_COLOUR, DC_LIGHT, UNZIGZAG};

/// The quality whose steps are all of one.
pub const BEST: u8 = 100;
/// From this quality on, each pixel has its own colour, and not one for four.
const OWN_COLOURS: u8 = 90;
const SIDE: usize = 8;
const AREA: usize = SIDE * SIDE;

/// Table K.1: the steps of the light.
static LIGHT_STEPS: [u8; AREA] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51,
    87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101,
    72, 92, 95, 98, 112, 100, 103, 99,
];
/// Table K.2: those of the colours, whose other steps are 99.
static COLOUR_STEPS: [[u8; 4]; 4] = [[17, 18, 24, 47], [18, 21, 26, 66], [24, 26, 56, 99], [47, 66, 99, 99]];
/// The cosines of the first nine parts of sixteen of a half turn.
static COSINES: [f64; 9] = [
    1.0,
    0.980_785_280_403_230_4,
    0.923_879_532_511_286_7,
    0.831_469_612_302_545_2,
    FRAC_1_SQRT_2,
    0.555_570_233_019_602_2,
    0.382_683_432_365_089_8,
    0.195_090_322_016_128_27,
    0.0,
];
/// The parts of a JFIF header after its length: the name, the version, no unit, square pixels and no small image.
const JFIF: [u8; 14] = *b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0";

/// The bits of the codes, from the first of each byte.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    kept: u32,
    count: u32,
}

impl Bits {
    /// Adds the last `count` bits of `bits`, 16 at most.
    fn add(&mut self, bits: u16, count: u8) {
        self.kept = self.kept << count | u32::from(bits);
        self.count += u32::from(count);
        while self.count >= 8 {
            self.count -= 8;
            let byte = (self.kept >> self.count) as u8;
            self.out.push(byte);
            // Without the zero it would be the start of a marker.
            if byte == 0xFF {
                self.out.push(0);
            }
        }
        self.kept &= (1 << self.count) - 1;
    }

    /// The bytes, whose last one ends with ones.
    fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            let missing = (8 - self.count) as u8;
            self.add((1 << missing) - 1, missing);
        }
        self.out
    }
}

/// The code and its length of each value of a table (annex C).
fn codes(table: &Codes) -> [(u16, u8); 256] {
    let mut out = [(0, 0); 256];
    let (mut code, mut values) = (0, table.values.iter());
    for (length, count) in (1..).zip(table.counts) {
        for value in values.by_ref().take(count.into()) {
            out[usize::from(*value)] = (code, length);
            code += 1;
        }
        code <<= 1;
    }
    out
}

/// What the light and the colours have each: the steps, by places of the block, and the codes.
struct Kind {
    steps: [u8; AREA],
    first: [(u16, u8); 256],
    others: [(u16, u8); 256],
}

impl Kind {
    fn new(steps: impl Fn(usize) -> u8, quality: u8, first: &Codes, others: &Codes) -> Self {
        let quality = u32::from(quality.clamp(1, BEST));
        // The scale of the library of the Independent JPEG Group, in hundredths.
        let scale = if quality < 50 { 5000 / quality } else { 200 - quality * 2 };
        let step = |place| ((u32::from(steps(place)) * scale + 50) / 100).clamp(1, 255) as u8;
        Self { steps: std::array::from_fn(step), first: codes(first), others: codes(others) }
    }

    /// Writes a block of samples, whose first coefficient goes as what it adds to `before`.
    fn write(&self, samples: &[f64; AREA], before: &mut i32, bits: &mut Bits) {
        let values = transformed(samples);
        let level = |at: usize| {
            let place = usize::from(UNZIGZAG[at]);
            (values[place] / f64::from(self.steps[place])).round() as i32
        };
        let first = level(0);
        let (size, rest) = magnitude(first - *before);
        *before = first;
        put(bits, self.first[usize::from(size)], rest, size);
        let mut zeros = 0;
        for level in (1..AREA).map(level) {
            if level == 0 {
                zeros += 1;
                continue;
            }
            while zeros > 15 {
                put(bits, self.others[0xF0], 0, 0);
                zeros -= 16;
            }
            let (size, rest) = magnitude(level);
            put(bits, self.others[zeros << 4 | usize::from(size)], rest, size);
            zeros = 0;
        }
        if zeros > 0 {
            put(bits, self.others[0], 0, 0);
        }
    }
}

fn put(bits: &mut Bits, (code, length): (u16, u8), rest: u16, size: u8) {
    bits.add(code, length);
    bits.add(rest, size);
}

/// How many bits a value takes, and those bits: a negative one has those of the value before it.
fn magnitude(value: i32) -> (u8, u16) {
    let size = (i32::BITS - value.unsigned_abs().leading_zeros()) as u8;
    let bits = if value < 0 { value - 1 } else { value };
    (size, (bits & ((1 << size) - 1)) as u16)
}

/// The cosine of `parts` of sixteen of a half turn.
fn cosine(parts: usize) -> f64 {
    let parts = parts % 32;
    let parts = if parts > 16 { 32 - parts } else { parts };
    if parts > 8 { -COSINES[16 - parts] } else { COSINES[parts] }
}

/// The coefficients of a block (A.3.3): one direction and then the other.
fn transformed(samples: &[f64; AREA]) -> [f64; AREA] {
    let weight = |of: usize, at: usize| {
        let scale = if of == 0 { COSINES[4] } else { 1.0 };
        scale * cosine((2 * at + 1) * of) / 2.0
    };
    let weights: [f64; AREA] = std::array::from_fn(|place| weight(place / SIDE, place % SIDE));
    // Each pass gives its result with the rows as columns, so two of them leave each one in its place.
    let pass = |values: &[f64; AREA]| -> [f64; AREA] {
        std::array::from_fn(|place| {
            let (of, row) = (place / SIDE, place % SIDE);
            (0..SIDE).map(|at| values[row * SIDE + at] * weights[of * SIDE + at]).sum()
        })
    };
    pass(&pass(samples))
}

/// The pixels, and how they are read outside of the image: as the last ones of the row and of the column.
struct Source<'a> {
    pixels: &'a [[u8; 3]],
    width: usize,
    height: usize,
}

impl Source<'_> {
    /// The light less 128, and the two colours (JFIF 1.02).
    fn at(&self, x: usize, y: usize) -> [f64; 3] {
        let place = y.min(self.height - 1) * self.width + x.min(self.width - 1);
        let [red, green, blue] = self.pixels[place].map(f64::from);
        [
            0.299 * red + 0.587 * green + 0.114 * blue - 128.0,
            -0.168_735_892 * red - 0.331_264_108 * green + 0.5 * blue,
            0.5 * red - 0.418_687_589 * green - 0.081_312_411 * blue,
        ]
    }

    /// The block of a component that starts in a place, where each sample is of `every` by `every` pixels.
    fn block(&self, component: usize, (left, top): (usize, usize), every: usize) -> [f64; AREA] {
        std::array::from_fn(|place| {
            let (x, y) = (left + place % SIDE * every, top + place / SIDE * every);
            let sum: f64 = (0..every * every).map(|at| self.at(x + at % every, y + at / every)[component]).sum();
            sum / (every * every) as f64
        })
    }
}

fn segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&(body.len() as u16 + 2).to_be_bytes());
    out.extend_from_slice(body);
}

fn header(width: u16, height: u16, sampling: u8, kinds: &[Kind; 2]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    segment(&mut out, 0xE0, &JFIF);
    for (number, kind) in (0..).zip(kinds) {
        let steps = UNZIGZAG.iter().map(|place| kind.steps[usize::from(*place)]);
        segment(&mut out, 0xDB, &[number].into_iter().chain(steps).collect::<Vec<u8>>());
    }
    let ([top, bottom], [left, right]) = (height.to_be_bytes(), width.to_be_bytes());
    let frame = [8, top, bottom, left, right, 3, 1, sampling << 4 | sampling, 0, 2, 0x11, 1, 3, 0x11, 1];
    segment(&mut out, 0xC0, &frame);
    for (number, table) in [(0x00, &DC_LIGHT), (0x10, &AC_LIGHT), (0x01, &DC_COLOUR), (0x11, &AC_COLOUR)] {
        segment(&mut out, 0xC4, &[&[number], &table.counts[..], table.values].concat());
    }
    segment(&mut out, 0xDA, &[3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);
    out
}

/// A JPEG that looks like the red, green and blue of `pixels`, by rows from the top: from the smallest file with a
/// `quality` of 1 to the nearest one with [`BEST`]. Nothing when there are not as many pixels as `width` by `height`, or
/// there are none.
#[must_use]
pub fn encode(pixels: &[[u8; 3]], width: u16, height: u16, quality: u8) -> Option<Vec<u8>> {
    let source = Source { pixels, width: width.into(), height: height.into() };
    if pixels.is_empty() || pixels.len() != source.width * source.height {
        return None;
    }
    let every = if quality < OWN_COLOURS { 2 } else { 1 };
    let colour = |place: usize| {
        let row = COLOUR_STEPS.get(place / SIDE);
        row.and_then(|row| row.get(place % SIDE)).copied().unwrap_or(99)
    };
    let light = Kind::new(|place| LIGHT_STEPS[place], quality, &DC_LIGHT, &AC_LIGHT);
    let kinds = [light, Kind::new(colour, quality, &DC_COLOUR, &AC_COLOUR)];
    let mut out = header(width, height, every as u8, &kinds);
    let [light, colour] = &kinds;
    let (mut bits, mut before) = (Bits::default(), [0; 3]);
    for top in (0..source.height).step_by(SIDE * every) {
        for left in (0..source.width).step_by(SIDE * every) {
            for at in 0..every * every {
                let place = (left + at % every * SIDE, top + at / every * SIDE);
                light.write(&source.block(0, place, 1), &mut before[0], &mut bits);
            }
            for component in [1, 2] {
                colour.write(&source.block(component, (left, top), every), &mut before[component], &mut bits);
            }
        }
    }
    out.extend(bits.finish());
    out.extend_from_slice(&[0xFF, 0xD9]);
    Some(out)
}
