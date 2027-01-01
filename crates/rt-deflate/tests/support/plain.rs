//! A reader of DEFLATE that takes one bit after another, as RFC 1951 explains it.

use rt_deflate::InflateError;

const LENGTHS: [(usize, u32); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// What a stream gives.
pub struct Plain {
    pub out: Vec<u8>,
    /// The bytes of the stream, or nothing when it does not end.
    pub end: Result<Option<usize>, InflateError>,
}

/// Why the reader stops.
enum Stop {
    NoInput,
    Error(InflateError),
}

impl From<InflateError> for Stop {
    fn from(error: InflateError) -> Self {
        Self::Error(error)
    }
}

/// The codes of an alphabet: the symbols of each length, in order.
struct Codes([Vec<usize>; 16]);

impl Codes {
    fn new(lengths: &[usize]) -> Result<Self, InflateError> {
        let of = |length| {
            lengths
                .iter()
                .enumerate()
                .filter(move |(_, own)| **own == length)
                .map(|(symbol, _)| symbol)
        };
        let codes: [Vec<usize>; 16] =
            std::array::from_fn(|length| of(length).filter(|_| length > 0).collect());
        let taken: usize =
            codes.iter().enumerate().map(|(length, symbols)| symbols.len() << (15 - length)).sum();
        let count: usize = codes.iter().map(Vec::len).sum();
        let is_one_bit = count == 1 && codes[1].len() == 1;
        let is_right = taken == 1 << 15 || count == 0 || is_one_bit;
        if is_right { Ok(Self(codes)) } else { Err(InflateError::Code) }
    }
}

struct Reader<'a> {
    stream: &'a [u8],
    /// The next bit.
    at: usize,
    out: Vec<u8>,
    limit: u64,
}

impl Reader<'_> {
    fn bits(&mut self, count: u32) -> Result<usize, Stop> {
        let mut value = 0;
        for place in 0..count {
            let byte = self.stream.get(self.at / 8).ok_or(Stop::NoInput)?;
            value |= usize::from(byte >> (self.at % 8) & 1) << place;
            self.at += 1;
        }
        Ok(value)
    }

    fn symbol(&mut self, codes: &Codes) -> Result<usize, Stop> {
        let (mut code, mut first) = (0, 0);
        if codes.0.iter().all(Vec::is_empty) {
            return Err(InflateError::Symbol.into());
        }
        for symbols in &codes.0[1..] {
            code = code << 1 | self.bits(1)?;
            first <<= 1;
            if let Some(symbol) = symbols.get(code - first) {
                return Ok(*symbol);
            }
            first += symbols.len();
        }
        Err(InflateError::Symbol.into())
    }

    fn has_room(&self, count: usize) -> Result<(), InflateError> {
        let length = u64::try_from(self.out.len() + count).expect("a length");
        if length > self.limit { Err(InflateError::TooLarge) } else { Ok(()) }
    }

    fn stored(&mut self) -> Result<(), Stop> {
        self.at = self.at.next_multiple_of(8);
        let (length, check) = (self.bits(16)?, self.bits(16)?);
        if length ^ check != 0xffff {
            return Err(InflateError::StoredLength.into());
        }
        let rest = &self.stream[self.at / 8..];
        let here = length.min(rest.len());
        self.has_room(here)?;
        self.out.extend_from_slice(&rest[..here]);
        self.at += 8 * here;
        if here < length { Err(Stop::NoInput) } else { Ok(()) }
    }

    fn tables(&mut self) -> Result<[Codes; 2], Stop> {
        let (literals, distances, count) =
            (self.bits(5)? + 257, self.bits(5)? + 1, self.bits(4)? + 4);
        if literals > 286 || distances > 30 {
            return Err(InflateError::Header.into());
        }
        let mut lengths = [0; 19];
        for place in &ORDER[..count] {
            lengths[*place] = self.bits(3)?;
        }
        let codes = Codes::new(&lengths)?;
        let mut lengths: Vec<usize> = Vec::new();
        while lengths.len() < literals + distances {
            let (times, length) = match self.symbol(&codes)? {
                16 => {
                    let last = *lengths.last().ok_or(InflateError::Header)?;
                    (3 + self.bits(2)?, last)
                }
                17 => (3 + self.bits(3)?, 0),
                18 => (11 + self.bits(7)?, 0),
                length => (1, length),
            };
            lengths.extend(std::iter::repeat_n(length, times));
        }
        if lengths.len() > literals + distances {
            return Err(InflateError::Header.into());
        }
        if lengths[256] == 0 {
            return Err(InflateError::Code.into());
        }
        Ok([Codes::new(&lengths[..literals])?, Codes::new(&lengths[literals..])?])
    }

    fn symbols(&mut self, [literals, distances]: &[Codes; 2]) -> Result<(), Stop> {
        loop {
            let symbol = self.symbol(literals)?;
            if let Ok(byte) = u8::try_from(symbol) {
                self.has_room(1)?;
                self.out.push(byte);
                continue;
            }
            if symbol == 256 {
                return Ok(());
            }
            let (base, extra) = *LENGTHS.get(symbol - 257).ok_or(InflateError::Symbol)?;
            let length = base + self.bits(extra)?;
            let symbol = self.symbol(distances)?;
            if symbol >= 30 {
                return Err(InflateError::Symbol.into());
            }
            // Two codes for each number of extra bits, after the first four.
            let extra = (symbol / 2).saturating_sub(1);
            let base = if symbol < 2 { symbol } else { (2 + symbol % 2) << extra };
            let distance = 1 + base + self.bits(u32::try_from(extra).expect("few bits"))?;
            if distance > self.out.len() {
                return Err(InflateError::Distance.into());
            }
            self.has_room(length)?;
            (0..length).for_each(|_| self.out.push(self.out[self.out.len() - distance]));
        }
    }

    fn blocks(&mut self) -> Result<(), Stop> {
        loop {
            let is_last = self.bits(1)? == 1;
            match self.bits(2)? {
                0 => self.stored()?,
                1 => {
                    let literals: Vec<usize> = (0..288)
                        .map(|symbol| match symbol {
                            144..256 => 9,
                            256..280 => 7,
                            _ => 8,
                        })
                        .collect();
                    self.symbols(&[Codes::new(&literals)?, Codes::new(&[5; 32])?])?;
                }
                2 => {
                    let tables = self.tables()?;
                    self.symbols(&tables)?;
                }
                _ => return Err(InflateError::BlockType.into()),
            }
            if is_last {
                return Ok(());
            }
        }
    }
}

/// Reads a whole stream.
pub fn read(stream: &[u8], limit: u64) -> Plain {
    let mut reader = Reader { stream, at: 0, out: Vec::new(), limit };
    let end = match reader.blocks() {
        Ok(()) => Ok(Some(reader.at.div_ceil(8))),
        Err(Stop::NoInput) => Ok(None),
        Err(Stop::Error(error)) => Err(error),
    };
    Plain { out: reader.out, end }
}
