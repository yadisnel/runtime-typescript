//! Which of the fonts of its family a font is: what an `@font-face` says of it.

use crate::data::Data;
use crate::sfnt::Font;

/// The weight of a font that does not say it.
const NORMAL: u16 = 400;
/// The weights that a style sheet can ask for.
const WEIGHTS: (u16, u16) = (1, 1000);
/// The bit of `fsSelection` in `OS/2` of an italic, and the one of `macStyle` in `head`.
const ITALIC: u16 = 1;
const MAC_ITALIC: u16 = 2;

/// The lightest and the boldest weight of a variable font.
fn axis(table: Data<'_>) -> Option<(u16, u16)> {
    let (first, count, size) = (table.index(4)?, table.index(8)?, table.index(10)?);
    let place = (0..count).map(|axis| first + axis * size).find(|at| table.bytes(*at, 4) == Some(b"wght"))?;
    // The numbers have 16 bits of fraction, which no weight uses.
    Some((table.u16(place + 4)?, table.u16(place + 12)?))
}

impl Font {
    /// Its weight, from 1 to 1000: the lightest and the boldest, which are the same when it is not variable.
    #[must_use]
    pub fn weights(&self) -> (u16, u16) {
        let own = || self.table(*b"OS/2").and_then(|table| table.u16(4)).filter(|weight| *weight != 0);
        let (least, most) = self.table(*b"fvar").and_then(axis).unwrap_or_else(|| {
            let weight = own().unwrap_or(NORMAL);
            (weight, weight)
        });
        (least.clamp(WEIGHTS.0, WEIGHTS.1), most.clamp(WEIGHTS.0, WEIGHTS.1))
    }

    /// Whether it is the italic of its family.
    #[must_use]
    pub fn is_italic(&self) -> bool {
        let has = |tag, at, bit| self.table(tag).and_then(|table| table.u16(at)).map(|flags| flags & bit != 0);
        has(*b"OS/2", 62, ITALIC).or_else(|| has(*b"head", 44, MAC_ITALIC)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::sfnt::Font;

    fn font(tables: &[(&[u8; 4], Vec<u8>)]) -> Font {
        let tables: BTreeMap<_, _> = tables.iter().map(|(tag, bytes)| (**tag, bytes.clone())).collect();
        Font { flavor: 0x0001_0000, tables }
    }

    /// `length` bytes with these numbers of 16 bits.
    fn table(length: usize, numbers: &[(usize, u16)]) -> Vec<u8> {
        let mut bytes = vec![0; length];
        for (at, number) in numbers {
            bytes[*at..at + 2].copy_from_slice(&number.to_be_bytes());
        }
        bytes
    }

    #[test]
    fn a_font_says_its_weight_and_its_style() {
        let bold = font(&[(b"OS/2", table(96, &[(4, 700), (62, 0x21)]))]);
        assert_eq!((bold.weights(), bold.is_italic()), ((700, 700), true));
        let plain = font(&[(b"OS/2", table(96, &[(62, 0x40)])), (b"head", table(54, &[(44, 2)]))]);
        assert_eq!((plain.weights(), plain.is_italic()), ((400, 400), false));
        let old = font(&[(b"head", table(54, &[(44, 2)]))]);
        assert_eq!((old.weights(), old.is_italic()), ((400, 400), true));
        assert_eq!(font(&[(b"OS/2", table(96, &[(4, 1200)]))]).weights(), (1000, 1000));
    }

    #[test]
    fn a_variable_font_says_all_its_weights() {
        let mut axes = table(56, &[(4, 16), (8, 2), (10, 20), (40, 100), (44, 400), (48, 900)]);
        axes[16..20].copy_from_slice(b"opsz");
        axes[36..40].copy_from_slice(b"wght");
        let own = table(96, &[(4, 400)]);
        assert_eq!(font(&[(b"fvar", axes.clone()), (b"OS/2", own.clone())]).weights(), (100, 900));
        axes[36..40].copy_from_slice(b"wdth");
        assert_eq!(font(&[(b"fvar", axes), (b"OS/2", own.clone())]).weights(), (400, 400));
        assert_eq!(font(&[(b"fvar", vec![0; 3]), (b"OS/2", own)]).weights(), (400, 400));
    }
}
