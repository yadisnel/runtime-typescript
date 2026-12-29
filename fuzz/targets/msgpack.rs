//! crates: rt-abi, rt-tz, rtc-analysis, rtc-codegen-common, rtc-codegen-cranelift, rtc-codegen-harness, rtc-ir, rtc-lower, rtc-resolve, rtc-types
//! `msgpack` of `rt:encoding` (027 FR-001, FR-004, T008): `fuzz/programs/msgpack.ts`, compiled once in the process,
//! refuses the bytes that the model of this file refuses, and writes the shortest form of what the other ones are.

#[path = "../programs/compiled.rs"]
mod compiled;

use std::fmt::Write as _;

use compiled::compiled;
use rtc_codegen_harness::Program;

const REFUSED: &str = "ERR_MSGPACK";
/// The program reads the value inside an object.
const OUTER: usize = 1;
const MOST_LEVELS: usize = 64;
const GREATEST_SAFE: f64 = 9_007_199_254_740_991.0;
/// The last millisecond of a `Date`.
const LAST_INSTANT: f64 = 8.64e15;

enum Value {
    Nil,
    Boolean(bool),
    Integer(i128),
    Float(f64),
    Text(String),
    Data(Vec<u8>),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
    Instant(f64),
}

struct Reader<'d> {
    rest: &'d [u8],
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let (taken, rest) = self.rest.split_at_checked(count)?;
        self.rest = rest;
        Some(taken)
    }

    fn unsigned(&mut self, width: usize) -> Option<u64> {
        Some(self.take(width)?.iter().fold(0, |value, byte| value << 8 | u64::from(*byte)))
    }

    fn signed(&mut self, width: usize) -> Option<i64> {
        let unused = 64 - 8 * width;
        Some((self.unsigned(width)? << unused).cast_signed() >> unused)
    }

    fn length(&mut self, width: usize) -> Option<usize> {
        usize::try_from(self.unsigned(width)?).ok()
    }

    fn text(&mut self, length: usize) -> Option<Value> {
        String::from_utf8(self.take(length)?.to_vec()).ok().map(Value::Text)
    }

    fn data(&mut self, length: usize) -> Option<Value> {
        self.take(length).map(|data| Value::Data(data.to_vec()))
    }

    fn list(&mut self, count: usize, level: usize) -> Option<Value> {
        let level = Some(level + 1).filter(|level| *level <= MOST_LEVELS)?;
        (0..count).map(|_| self.value(level)).collect::<Option<Vec<_>>>().map(Value::List)
    }

    /// The last value of a key stays, in the place of the first.
    fn map(&mut self, count: usize, level: usize) -> Option<Value> {
        let level = Some(level + 1).filter(|level| *level <= MOST_LEVELS)?;
        let mut entries: Vec<(String, Value)> = Vec::new();
        for _ in 0..count {
            let Value::Text(key) = self.value(level)? else { return None };
            let value = self.value(level)?;
            match entries.iter_mut().find(|(known, _)| *known == key) {
                Some(entry) => entry.1 = value,
                None => entries.push((key, value)),
            }
        }
        entries.sort_by_key(|(key, _)| place(key).map_or(u64::MAX, u64::from));
        Some(Value::Map(entries))
    }

    fn extension(&mut self, length: usize) -> Option<Value> {
        let kind = self.signed(1)?;
        let (nanoseconds, seconds) = match (kind, length) {
            (-1, 4) => (0, self.unsigned(4)?.cast_signed()),
            (-1, 8) => {
                let both = self.unsigned(8)?;
                (both >> 34, (both & 0x3_ffff_ffff).cast_signed())
            }
            (-1, 12) => (self.unsigned(4)?, self.signed(8)?),
            _ => return None,
        };
        let time = seconds as f64 * 1000.0 + (nanoseconds / 1_000_000) as f64;
        (nanoseconds < 1_000_000_000 && time.abs() <= LAST_INSTANT).then_some(Value::Instant(time))
    }

    fn value(&mut self, level: usize) -> Option<Value> {
        let code = usize::try_from(self.unsigned(1)?).ok()?;
        Some(match code {
            0x00..=0x7f => Value::Integer(code as i128),
            0x80..=0x8f => self.map(code - 0x80, level)?,
            0x90..=0x9f => self.list(code - 0x90, level)?,
            0xa0..=0xbf => self.text(code - 0xa0)?,
            0xc0 => Value::Nil,
            0xc2 | 0xc3 => Value::Boolean(code == 0xc3),
            0xc4..=0xc6 => {
                let length = self.length(1 << (code - 0xc4))?;
                self.data(length)?
            }
            0xc7..=0xc9 => {
                let length = self.length(1 << (code - 0xc7))?;
                self.extension(length)?
            }
            0xca => Value::Float(f64::from(f32::from_bits(u32::try_from(self.unsigned(4)?).ok()?))),
            0xcb => Value::Float(f64::from_bits(self.unsigned(8)?)),
            0xcc..=0xcf => Value::Integer(i128::from(self.unsigned(1 << (code - 0xcc))?)),
            0xd0..=0xd3 => Value::Integer(i128::from(self.signed(1 << (code - 0xd0))?)),
            0xd4..=0xd8 => self.extension(1 << (code - 0xd4))?,
            0xd9..=0xdb => {
                let length = self.length(1 << (code - 0xd9))?;
                self.text(length)?
            }
            0xdc | 0xdd => {
                let count = self.length(2 << (code - 0xdc))?;
                self.list(count, level)?
            }
            0xde | 0xdf => {
                let count = self.length(2 << (code - 0xde))?;
                self.map(count, level)?
            }
            0xe0..=0xff => Value::Integer(code as i128 - 0x100),
            _ => return None,
        })
    }
}

/// The place that a key of digits has before the others in an object.
fn place(key: &str) -> Option<u32> {
    key.parse().ok().filter(|place: &u32| *place != u32::MAX && place.to_string() == key)
}

/// The shortest code among `codes`, each with the bytes of its count, that holds `count`.
fn head(out: &mut Vec<u8>, count: u64, codes: &[(u8, usize)]) {
    for (code, width) in codes {
        if *width == 8 || count >> (8 * width) == 0 {
            out.push(*code);
            out.extend(&count.to_be_bytes()[8 - width..]);
            return;
        }
    }
}

fn integer(out: &mut Vec<u8>, value: i128) {
    match value {
        -32..=127 => out.push(value.to_be_bytes()[15]),
        128.. => head(out, u64::try_from(value).expect("64 bits"), &[(0xcc, 1), (0xcd, 2), (0xce, 4), (0xcf, 8)]),
        _ => {
            let (code, width) = match value {
                -0x80.. => (0xd0, 1),
                -0x8000.. => (0xd1, 2),
                -0x8000_0000.. => (0xd2, 4),
                _ => (0xd3, 8),
            };
            out.push(code);
            out.extend(&value.to_be_bytes()[16 - width..]);
        }
    }
}

fn instant(out: &mut Vec<u8>, time: f64) {
    let time = time as i64;
    let (seconds, nanoseconds) = (time.div_euclid(1000), time.rem_euclid(1000).cast_unsigned() * 1_000_000);
    match u64::try_from(seconds) {
        Ok(seconds) if nanoseconds == 0 && seconds >> 32 == 0 => {
            out.extend([0xd6, 0xff]);
            out.extend(&seconds.to_be_bytes()[4..]);
        }
        Ok(seconds) if seconds >> 34 == 0 => {
            out.extend([0xd7, 0xff]);
            out.extend((nanoseconds << 34 | seconds).to_be_bytes());
        }
        _ => {
            out.extend([0xc7, 12, 0xff]);
            out.extend(&nanoseconds.to_be_bytes()[4..]);
            out.extend(seconds.to_be_bytes());
        }
    }
}

fn write(out: &mut Vec<u8>, value: &Value) {
    match value {
        Value::Nil => out.push(0xc0),
        Value::Boolean(value) => out.push(0xc2 + u8::from(*value)),
        Value::Integer(value) => integer(out, *value),
        Value::Float(value) => {
            let is_minus_zero = *value == 0.0 && value.is_sign_negative();
            if value.fract() == 0.0 && value.abs() <= GREATEST_SAFE && !is_minus_zero {
                integer(out, *value as i128);
            } else {
                out.push(0xcb);
                let bits = if value.is_nan() { 0x7ff8_0000_0000_0000 } else { value.to_bits() };
                out.extend(bits.to_be_bytes());
            }
        }
        Value::Text(text) => {
            match text.len() {
                length @ 0..32 => out.push(0xa0 + length as u8),
                length => head(out, length as u64, &[(0xd9, 1), (0xda, 2), (0xdb, 4)]),
            }
            out.extend(text.as_bytes());
        }
        Value::Data(data) => {
            head(out, data.len() as u64, &[(0xc4, 1), (0xc5, 2), (0xc6, 4)]);
            out.extend(data);
        }
        Value::List(list) => {
            match list.len() {
                length @ 0..16 => out.push(0x90 + length as u8),
                length => head(out, length as u64, &[(0xdc, 2), (0xdd, 4)]),
            }
            list.iter().for_each(|value| write(out, value));
        }
        Value::Map(entries) => {
            match entries.len() {
                length @ 0..16 => out.push(0x80 + length as u8),
                length => head(out, length as u64, &[(0xde, 2), (0xdf, 4)]),
            }
            for (key, value) in entries {
                write(out, &Value::Text(key.clone()));
                write(out, value);
            }
        }
        Value::Instant(time) => instant(out, *time),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("a text");
        text
    })
}

/// What the program has to say of `data`.
fn expected(data: &[u8]) -> String {
    let mut reader = Reader { rest: data };
    let Some(value) = reader.value(OUTER).filter(|_| reader.rest.is_empty()) else { return REFUSED.to_owned() };
    let mut out = Vec::new();
    write(&mut out, &value);
    hex(&out)
}

thread_local! {
    /// The process has one program, on the thread that fuzzes.
    static COMPILED: Program = compiled(include_str!("../programs/msgpack.ts"));
}

/// Compiles the program.
pub fn prepare() {
    COMPILED.with(|_| ());
}

/// Checks the input, which is the bytes of a value.
pub fn fuzz(data: &[u8]) {
    let text = hex(data);
    COMPILED.with(|program| assert_eq!(program.call_with("fuzz", ["", text.as_str()]), expected(data)));
}
