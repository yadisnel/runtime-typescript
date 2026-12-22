//! The Unicode and CLDR tables collation needs, and their binary form. `rt-cldrgen` builds them from
//! the pinned files (D-050) and `rt-cldr` holds the result.
//!
//! The weights are ICU's, from CLDR's `FractionalUCA.txt`: a primary of up to four bytes, a
//! secondary and a tertiary of up to two, left-aligned, with the common weight `05`. The two top
//! bits of the tertiary carry the case (`00` lower, `01` mixed, `10` upper), as in ICU.
//!
//! Layout, little-endian: the magic, the UCA version, then each section as a count
//! followed by its records.

use std::fmt;

const MAGIC: &[u8; 8] = b"RTCOLL01";

/// The bits of the first code point of a run of ideographs in the binary form; the others hold how many follow.
const HAN_BITS: u32 = 18;

/// A collation element: three weights, left-aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ce {
    /// Primary weight.
    pub primary: u32,
    /// Secondary weight.
    pub secondary: u16,
    /// Tertiary weight, with the case in its two top bits.
    pub tertiary: u16,
}

/// The primary of U+FFFE, the lowest, which is never variable (ICU's merge separator).
pub const MERGE_SEPARATOR_PRIMARY: u32 = 0x0200_0000;

/// The common secondary and tertiary weight, `05`.
pub const COMMON_WEIGHT16: u16 = 0x0500;

/// The order of the ideographs that no tailoring moves: by radical and strokes, as `FractionalUCA.txt` lists them for
/// ICU. The collations of ICU 78 that sort by radical have no rules of their own for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HanOrder {
    /// First and last code point of each run, and the place of the first; sorted by code point.
    runs: Vec<(u32, u32, u32)>,
}

impl HanOrder {
    /// The order of `runs` of code points, first and last, one after the other.
    #[must_use]
    pub fn new(runs: impl IntoIterator<Item = (u32, u32)>) -> HanOrder {
        let mut place = 0;
        let mut runs: Vec<_> = runs
            .into_iter()
            .map(|(lo, hi)| {
                let run = (lo, hi, place);
                place += hi - lo + 1;
                run
            })
            .collect();
        runs.sort_unstable();
        HanOrder { runs }
    }

    /// The place of an ideograph; `None` if `cp` is not one of them.
    #[must_use]
    pub fn place(&self, cp: u32) -> Option<u32> {
        let next = self.runs.partition_point(|(lo, _, _)| *lo <= cp);
        let (lo, hi, place) = *self.runs.get(next.checked_sub(1)?)?;
        (cp <= hi).then(|| place + (cp - lo))
    }

    /// The implicit primary of a code point the tables do not list: the ideographs in their order and then every other
    /// code point, all after `[last regular]` and before `[first trailing]`. Each is one element with common secondary
    /// and tertiary, as in ICU, and leaves room after it for tailored primaries.
    #[must_use]
    pub fn implicit_primary(&self, cp: u32) -> u32 {
        self.place(cp).map_or(FIRST_UNASSIGNED + (cp << 4), |place| FIRST_HAN + (place << 8))
    }
}

/// The primary of the first ideograph.
pub const FIRST_HAN: u32 = 0xE000_0000;

/// The primary of U+0000 as a code point without assignment: where that group starts.
pub const FIRST_UNASSIGNED: u32 = 0xE500_0000;

/// What the generator extracts from Unicode and CLDR.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    /// UCA version, as `8.0.0`.
    pub version: String,
    /// The highest variable primary (`[variable top]`): with `shifted`, elements with a primary
    /// from 1 to it are ignorable at the first three levels.
    pub variable_top: u32,
    /// Every collation element; mappings point into it.
    pub ces: Vec<Ce>,
    /// Single code points: code point, first element, number of elements; sorted.
    pub singles: Vec<(u32, u32, u8)>,
    /// Contractions: code points, first element, number of elements; sorted.
    pub contractions: Vec<(Vec<u32>, u32, u8)>,
    /// Mappings in context (`L|·`): the code points that must come just before, the string,
    /// first element and number of elements; sorted.
    pub contexts: Vec<(Vec<u32>, Vec<u32>, u32, u8)>,
    /// Canonical decompositions, one level: code point and what it decomposes into; sorted.
    pub decompositions: Vec<(u32, Vec<u32>)>,
    /// Canonical combining classes other than 0; sorted.
    pub combining: Vec<(u32, u8)>,
    /// The order of the ideographs.
    pub han: HanOrder,
    /// The first primary of the numbers `numericOrdering` makes (FractionalUCA's `FDD0 0034`).
    pub numeric_primary: u32,
    /// Decimal digits (`Nd`) and their values, for `numericOrdering`; sorted.
    pub digits: Vec<(u32, u8)>,
    /// The groups `[reorder]` and `maxVariable` work on: first primary and codes (`space`,
    /// `punct`, `symbol`, `currency`, `digit`, ISO 15924 scripts); sorted by primary.
    pub groups: Vec<(u32, Vec<String>)>,
}

/// Bytes that are not collation tables of this format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataError(pub(crate) &'static str);

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not collation tables: {}", self.0)
    }
}

impl std::error::Error for DataError {}

impl Tables {
    /// The tables in their binary form.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer(Vec::new());
        w.0.extend_from_slice(MAGIC);
        w.bytes(self.version.as_bytes());
        w.u32(self.variable_top);
        w.count(self.ces.len());
        for ce in &self.ces {
            w.u32(ce.primary);
            w.u16(ce.secondary);
            w.u16(ce.tertiary);
        }
        w.count(self.singles.len());
        for (cp, start, len) in &self.singles {
            w.u32(*cp);
            w.u32(*start);
            w.0.push(*len);
        }
        w.count(self.contractions.len());
        for (cps, start, len) in &self.contractions {
            w.cps(cps);
            w.u32(*start);
            w.0.push(*len);
        }
        w.count(self.contexts.len());
        for (before, cps, start, len) in &self.contexts {
            w.cps(before);
            w.cps(cps);
            w.u32(*start);
            w.0.push(*len);
        }
        w.count(self.decompositions.len());
        for (cp, to) in &self.decompositions {
            w.u32(*cp);
            w.cps(to);
        }
        w.count(self.combining.len());
        for (cp, class) in &self.combining {
            w.u32(*cp);
            w.0.push(*class);
        }
        w.count(self.han.runs.len());
        let mut runs = self.han.runs.clone();
        runs.sort_unstable_by_key(|(_, _, place)| *place);
        for (lo, hi, _) in runs {
            // A code point has 18 bits up to the last plane with ideographs.
            w.u32((hi - lo) << HAN_BITS | lo);
        }
        w.u32(self.numeric_primary);
        w.count(self.digits.len());
        for (cp, v) in &self.digits {
            w.u32(*cp);
            w.0.push(*v);
        }
        w.count(self.groups.len());
        for (start, codes) in &self.groups {
            w.u32(*start);
            w.count(codes.len());
            for c in codes {
                w.bytes(c.as_bytes());
            }
        }
        w.0
    }

    /// The tables read back from their binary form.
    pub fn from_bytes(b: &[u8]) -> Result<Tables, DataError> {
        let mut r = Reader { b, pos: 0 };
        if r.take(8)? != MAGIC {
            return Err(DataError("another format or version"));
        }
        let version =
            String::from_utf8(r.bytes()?.to_vec()).map_err(|_| DataError("version not UTF-8"))?;
        let variable_top = r.u32()?;
        let ces = (0..r.count()?)
            .map(|_| Ok(Ce { primary: r.u32()?, secondary: r.u16()?, tertiary: r.u16()? }))
            .collect::<Result<_, _>>()?;
        let singles =
            (0..r.count()?).map(|_| Ok((r.u32()?, r.u32()?, r.u8()?))).collect::<Result<_, _>>()?;
        let contractions =
            (0..r.count()?).map(|_| Ok((r.cps()?, r.u32()?, r.u8()?))).collect::<Result<_, _>>()?;
        let contexts = (0..r.count()?)
            .map(|_| Ok((r.cps()?, r.cps()?, r.u32()?, r.u8()?)))
            .collect::<Result<_, _>>()?;
        let decompositions =
            (0..r.count()?).map(|_| Ok((r.u32()?, r.cps()?))).collect::<Result<_, _>>()?;
        let combining =
            (0..r.count()?).map(|_| Ok((r.u32()?, r.u8()?))).collect::<Result<_, _>>()?;
        let han = (0..r.count()?)
            .map(|_| r.u32().map(|run| (run & ((1 << HAN_BITS) - 1), run >> HAN_BITS)))
            .map(|run| run.map(|(lo, more)| (lo, lo + more)))
            .collect::<Result<Vec<_>, _>>()?;
        let numeric_primary = r.u32()?;
        let digits = (0..r.count()?).map(|_| Ok((r.u32()?, r.u8()?))).collect::<Result<_, _>>()?;
        let groups = (0..r.count()?)
            .map(|_| {
                let start = r.u32()?;
                let codes = (0..r.count()?)
                    .map(|_| {
                        String::from_utf8(r.bytes()?.to_vec())
                            .map_err(|_| DataError("a code not UTF-8"))
                    })
                    .collect::<Result<_, _>>()?;
                Ok((start, codes))
            })
            .collect::<Result<_, _>>()?;
        if r.pos != b.len() {
            return Err(DataError("bytes left over"));
        }
        Ok(Tables {
            version,
            variable_top,
            ces,
            singles,
            contractions,
            contexts,
            decompositions,
            combining,
            han: HanOrder::new(han),
            numeric_primary,
            digits,
            groups,
        })
    }
}

pub(crate) struct Writer(pub(crate) Vec<u8>);

impl Writer {
    pub(crate) fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn count(&mut self, n: usize) {
        self.u32(u32::try_from(n).expect("tables fit in u32 counts"));
    }
    pub(crate) fn bytes(&mut self, b: &[u8]) {
        self.count(b.len());
        self.0.extend_from_slice(b);
    }
    pub(crate) fn cps(&mut self, cps: &[u32]) {
        self.0.push(u8::try_from(cps.len()).expect("short sequences"));
        for cp in cps {
            self.u32(*cp);
        }
    }
}

pub(crate) struct Reader<'a> {
    pub(crate) b: &'a [u8],
    pub(crate) pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], DataError> {
        let s = self.b.get(self.pos..self.pos + n).ok_or(DataError("cut short"))?;
        self.pos += n;
        Ok(s)
    }
    pub(crate) fn u8(&mut self) -> Result<u8, DataError> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn u16(&mut self) -> Result<u16, DataError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().expect("2 bytes")))
    }
    pub(crate) fn u32(&mut self) -> Result<u32, DataError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes")))
    }
    pub(crate) fn count(&mut self) -> Result<usize, DataError> {
        Ok(self.u32()? as usize)
    }
    pub(crate) fn bytes(&mut self) -> Result<&'a [u8], DataError> {
        let n = self.count()?;
        self.take(n)
    }
    pub(crate) fn cps(&mut self) -> Result<Vec<u32>, DataError> {
        let n = self.u8()?;
        (0..n).map(|_| self.u32()).collect()
    }
}
