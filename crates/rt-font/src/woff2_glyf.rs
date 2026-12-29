//! The outlines and the metrics that WOFF2 writes in another way (section 5 of the recommendation).

use crate::data::{Data, pad, put16, put32};

const HEADER: usize = 36;
const COMPOSITE: u16 = u16::MAX;
/// The bits of a simple glyph.
const ON_CURVE: u8 = 1;
const X_SHORT: u8 = 2;
const Y_SHORT: u8 = 4;
const REPEAT: u8 = 8;
/// The sign of a short distance, or a distance of 0 when it is not short.
const X_SAME: u8 = 16;
const Y_SAME: u8 = 32;
const OVERLAP: u8 = 64;
/// The bits of a part of a composite glyph.
const WORDS: u16 = 1;
const SCALE: u16 = 1 << 3;
const MORE: u16 = 1 << 5;
const TWO_SCALES: u16 = 1 << 6;
const MATRIX: u16 = 1 << 7;
const INSTRUCTIONS: u16 = 1 << 8;

/// The tables `glyf` and `loca`, and the left side of each glyph.
pub(crate) struct Outlines {
    pub glyf: Vec<u8>,
    pub loca: Vec<u8>,
    pub lefts: Vec<i16>,
}

/// One of the parts of the table, which is read from its start to its end.
struct Stream<'a> {
    data: Data<'a>,
    at: usize,
}

impl<'a> Stream<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let bytes = self.data.bytes(self.at, length)?;
        self.at += length;
        Some(bytes)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    fn u16(&mut self) -> Option<u16> {
        Data(self.take(2)?).u16(0)
    }

    /// A number of 16 bits that is short when it is small.
    fn short(&mut self) -> Option<u16> {
        match self.u8()? {
            253 => self.u16(),
            254 => Some(506 + u16::from(self.u8()?)),
            255 => Some(253 + u16::from(self.u8()?)),
            value => Some(u16::from(value)),
        }
    }
}

/// A point, with its distances from the one before it.
struct Point {
    x: i16,
    y: i16,
    is_on_curve: bool,
}

struct Streams<'a> {
    contours: Stream<'a>,
    points: Stream<'a>,
    flags: Stream<'a>,
    glyphs: Stream<'a>,
    composites: Stream<'a>,
    boxes: Stream<'a>,
    instructions: Stream<'a>,
    /// A bit for each glyph with a box of its own, and another for each one whose contours overlap.
    has_box: &'a [u8],
    overlaps: &'a [u8],
}

fn has_bit(bits: &[u8], place: usize) -> bool {
    bits.get(place / 8).is_some_and(|byte| byte & 0x80 >> (place % 8) != 0)
}

pub(crate) fn outlines(data: Data<'_>) -> Option<Outlines> {
    let count = data.index(4)?;
    let is_long = data.u16(6)? != 0;
    let mut at = HEADER;
    let mut next = |place: usize| {
        let length = data.long(8 + 4 * place)?;
        let stream = Stream { data: Data(data.bytes(at, length)?), at: 0 };
        at += length;
        Some(stream)
    };
    let (contours, points, flags, glyphs) = (next(0)?, next(1)?, next(2)?, next(3)?);
    let (composites, mut boxes, instructions) = (next(4)?, next(5)?, next(6)?);
    let has_box = boxes.take(4 * count.div_ceil(32))?;
    let overlaps = if data.u16(2)? & 1 == 0 { &[] } else { data.bytes(at, count.div_ceil(8))? };
    let mut streams = Streams { contours, points, flags, glyphs, composites, boxes, instructions, has_box, overlaps };
    let mut out = Outlines { glyf: Vec::new(), loca: Vec::new(), lefts: Vec::with_capacity(count) };
    for glyph in 0..count {
        put_place(&mut out.loca, out.glyf.len(), is_long)?;
        let start = out.glyf.len();
        streams.glyph(glyph, &mut out.glyf)?;
        out.lefts.push(Data(&out.glyf).i16(start + 2).unwrap_or_default());
        pad(&mut out.glyf, 4);
    }
    put_place(&mut out.loca, out.glyf.len(), is_long)?;
    Some(out)
}

/// Adds the place of a glyph to `loca`.
pub(crate) fn put_place(loca: &mut Vec<u8>, place: usize, is_long: bool) -> Option<()> {
    if is_long {
        put32(loca, u32::try_from(place).ok()?);
    } else {
        put16(loca, u16::try_from(place / 2).ok()?);
    }
    Some(())
}

impl Streams<'_> {
    fn glyph(&mut self, glyph: usize, out: &mut Vec<u8>) -> Option<()> {
        let own_box = has_bit(self.has_box, glyph);
        match self.contours.u16()? {
            0 => (!own_box).then_some(()),
            COMPOSITE => {
                put16(out, COMPOSITE);
                out.extend_from_slice(self.boxes.take(8).filter(|_| own_box)?);
                self.composite(out)
            }
            contours => self.simple(contours, own_box, has_bit(self.overlaps, glyph), out),
        }
    }

    fn composite(&mut self, out: &mut Vec<u8>) -> Option<()> {
        let mut has_instructions = false;
        loop {
            let flags = self.composites.u16()?;
            put16(out, flags);
            out.extend_from_slice(self.composites.take(rest_of_part(flags))?);
            has_instructions |= flags & INSTRUCTIONS != 0;
            if flags & MORE == 0 {
                break;
            }
        }
        if has_instructions { self.program(out) } else { Some(()) }
    }

    /// The instructions of a glyph, after their length.
    fn program(&mut self, out: &mut Vec<u8>) -> Option<()> {
        let length = self.glyphs.short()?;
        put16(out, length);
        out.extend_from_slice(self.instructions.take(usize::from(length))?);
        Some(())
    }

    fn simple(&mut self, contours: u16, own_box: bool, overlaps: bool, out: &mut Vec<u8>) -> Option<()> {
        let (mut ends, mut total) = (Vec::new(), 0_u16);
        for _ in 0..contours {
            total = total.checked_add(self.points.short()?)?;
            ends.push(total.checked_sub(1)?);
        }
        let points: Vec<Point> = (0..total).map(|_| self.point()).collect::<Option<_>>()?;
        put16(out, contours);
        if own_box {
            out.extend_from_slice(self.boxes.take(8)?);
        } else {
            for side in box_of(&points) {
                put16(out, side.cast_unsigned());
            }
        }
        for end in ends {
            put16(out, end);
        }
        self.program(out)?;
        put_points(out, &points, overlaps);
        Some(())
    }

    /// Reads a point: its flag says how many bytes its distances have, and what is not in them.
    fn point(&mut self) -> Option<Point> {
        let flag = self.flags.u8()?;
        let is_on_curve = flag & 0x80 == 0;
        let flag = i32::from(flag & 0x7F);
        let length = match flag {
            0..84 => 1,
            84..120 => 2,
            120..124 => 3,
            _ => 4,
        };
        let bytes = self.glyphs.take(length)?;
        let byte = |place: usize| i32::from(bytes[place]);
        let signed = |flag: i32, value: i32| if flag & 1 == 0 { -value } else { value };
        let (x, y) = match flag {
            0..10 => (0, signed(flag, ((flag & 0x0E) << 7) + byte(0))),
            10..20 => (signed(flag, (((flag - 10) & 0x0E) << 7) + byte(0)), 0),
            20..84 => {
                let high = flag - 20;
                let x = 1 + (high & 0x30) + (byte(0) >> 4);
                (signed(flag, x), signed(flag >> 1, 1 + ((high & 0x0C) << 2) + (byte(0) & 0x0F)))
            }
            84..120 => {
                let high = flag - 84;
                let x = 1 + ((high / 12) << 8) + byte(0);
                (signed(flag, x), signed(flag >> 1, 1 + (((high % 12) >> 2) << 8) + byte(1)))
            }
            120..124 => {
                let x = (byte(0) << 4) + (byte(1) >> 4);
                (signed(flag, x), signed(flag >> 1, ((byte(1) & 0x0F) << 8) + byte(2)))
            }
            _ => (signed(flag, (byte(0) << 8) + byte(1)), signed(flag >> 1, (byte(2) << 8) + byte(3))),
        };
        Some(Point { x: i16::try_from(x).ok()?, y: i16::try_from(y).ok()?, is_on_curve })
    }
}

/// How many bytes follow the flags of a part of a composite glyph.
pub(crate) const fn rest_of_part(flags: u16) -> usize {
    let places = if flags & WORDS == 0 { 2 } else { 4 };
    let scales = if flags & SCALE != 0 {
        2
    } else if flags & TWO_SCALES != 0 {
        4
    } else if flags & MATRIX != 0 {
        8
    } else {
        0
    };
    // The glyph, where it goes and how it is scaled.
    2 + places + scales
}

/// Whether another part follows the one with `flags`.
pub(crate) const fn has_more(flags: u16) -> bool {
    flags & MORE != 0
}

/// The smallest box with the points: its left, bottom, right and top.
fn box_of(points: &[Point]) -> [i16; 4] {
    let (mut x, mut y) = (0_i16, 0_i16);
    let mut sides = None;
    for point in points {
        (x, y) = (x.wrapping_add(point.x), y.wrapping_add(point.y));
        let [left, bottom, right, top] = sides.unwrap_or([x, y, x, y]);
        sides = Some([left.min(x), bottom.min(y), right.max(x), top.max(y)]);
    }
    sides.unwrap_or_default()
}

/// The flag of a distance and its bytes.
fn distance(value: i16, short: u8, same: u8, out: &mut Vec<u8>) -> u8 {
    match (value, u8::try_from(value.unsigned_abs())) {
        (0, _) => same,
        (_, Ok(small)) => {
            out.push(small);
            if value > 0 { short | same } else { short }
        }
        _ => {
            put16(out, value.cast_unsigned());
            0
        }
    }
}

/// Writes the flags and the distances of the points as `glyf` has them.
fn put_points(out: &mut Vec<u8>, points: &[Point], overlaps: bool) {
    let (mut flags, mut xs, mut ys) = (Vec::new(), Vec::new(), Vec::new());
    for (place, point) in points.iter().enumerate() {
        let curve = if point.is_on_curve { ON_CURVE } else { 0 };
        let first = if place == 0 && overlaps { OVERLAP } else { 0 };
        let x = distance(point.x, X_SHORT, X_SAME, &mut xs);
        flags.push(curve | first | x | distance(point.y, Y_SHORT, Y_SAME, &mut ys));
    }
    for run in flags.chunk_by(|one, other| one == other) {
        for part in run.chunks(1 + usize::from(u8::MAX)) {
            let more = u8::try_from(part.len() - 1).unwrap_or(u8::MAX);
            if more < 2 {
                out.extend_from_slice(part);
            } else {
                out.extend_from_slice(&[part[0] | REPEAT, more]);
            }
        }
    }
    out.extend_from_slice(&xs);
    out.extend_from_slice(&ys);
}

/// The table `hmtx` without the transformation that leaves out what the outlines say. `count` glyphs have their own width.
pub(crate) fn metrics(data: Data<'_>, count: usize, lefts: &[i16]) -> Option<Vec<u8>> {
    let mut stream = Stream { data, at: 0 };
    let flags = stream.u8()?;
    let widths: Vec<u16> = (0..count).map(|_| stream.u16()).collect::<Option<_>>()?;
    let mut out = Vec::new();
    for (glyph, own) in lefts.iter().enumerate() {
        let is_left_out = flags & if glyph < count { 1 } else { 2 } != 0;
        let left = if is_left_out { own.cast_unsigned() } else { stream.u16()? };
        if let Some(width) = widths.get(glyph) {
            put16(&mut out, *width);
        }
        put16(&mut out, left);
    }
    Some(out)
}
