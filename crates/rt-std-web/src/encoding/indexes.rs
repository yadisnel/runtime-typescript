//! The indexes of the Encoding Standard, which the tests write from its `indexes.json`: a character for each pointer, in
//! two bytes, and 0 where there is none.

use super::Encoding;

/// The characters of an index by their pointer.
pub struct Index(&'static [u8]);

pub static GB18030: Index = Index(include_bytes!("../../data/gb18030.bin"));
/// The characters of the plane 2 are here without it: see [`big5_plane`].
pub static BIG5: Index = Index(include_bytes!("../../data/big5.bin"));
pub static EUC_KR: Index = Index(include_bytes!("../../data/euc-kr.bin"));
pub static JIS0208: Index = Index(include_bytes!("../../data/jis0208.bin"));
pub static JIS0212: Index = Index(include_bytes!("../../data/jis0212.bin"));
/// The upper half of each encoding of a byte, in the order of [`Encoding::ALL`].
static SINGLE: Index = Index(include_bytes!("../../data/single-byte.bin"));
/// A bit for each pointer of Big5 whose character is of the plane 2.
static BIG5_PLANE: &[u8] = include_bytes!("../../data/big5-plane.bin");
/// Pairs of a pointer of four bytes of gb18030 and the character where its range starts, each in four bytes.
static RANGES: &[u8] = include_bytes!("../../data/gb18030-ranges.bin");

/// The characters of a half of a byte.
const HALF: usize = 128;
const PLANE: u32 = 0x2_0000;
const RANGE_BYTES: usize = 8;

impl Index {
    pub fn point(&self, pointer: usize) -> Option<u32> {
        let point = self.0.get(2 * pointer..2 * pointer + 2)?;
        Some(u32::from(u16::from_le_bytes([point[0], point[1]]))).filter(|&point| point != 0)
    }

    /// The character of `pointer`.
    pub fn get(&self, pointer: usize) -> Option<char> {
        self.point(pointer).and_then(char::from_u32)
    }
}

/// What the index of Big5 leaves out of the character of `pointer`.
pub fn big5_plane(pointer: usize) -> u32 {
    let is_in_plane = BIG5_PLANE.get(pointer / 8).is_some_and(|bits| bits >> (pointer % 8) & 1 == 1);
    if is_in_plane { PLANE } else { 0 }
}

/// The character of a pointer of four bytes of gb18030.
pub fn gb18030_range(pointer: u32) -> Option<char> {
    match pointer {
        7457 => return Some('\u{e7c7}'),
        39_420..189_000 | 1_237_576.. => return None,
        _ => {}
    }
    let (ranges, _) = RANGES.as_chunks::<RANGE_BYTES>();
    let start = |range: &[u8; RANGE_BYTES]| u32::from_le_bytes([range[0], range[1], range[2], range[3]]);
    let range = ranges.get(ranges.partition_point(|range| start(range) <= pointer).checked_sub(1)?)?;
    let point = u32::from_le_bytes([range[4], range[5], range[6], range[7]]);
    char::from_u32(point + pointer - start(range))
}

/// The character of `byte`, from 0x80 up, in an encoding of one byte for each character.
pub fn single_byte(encoding: Encoding, byte: u8) -> Option<char> {
    let place = encoding as usize - Encoding::Ibm866 as usize;
    SINGLE.get(place * HALF + usize::from(byte) - HALF)
}
