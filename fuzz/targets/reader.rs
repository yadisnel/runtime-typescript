//! crates: rt-abi, rtc-analysis, rtc-codegen-common, rtc-codegen-cranelift, rtc-codegen-harness, rtc-ir, rtc-lower, rtc-resolve, rtc-types
//! `Reader` of `rt:bytes` (024 FR-001, FR-004, T010): `fuzz/programs/reader.ts`, compiled once in the process, reads any
//! bytes with any sequence of its methods, and gives the values, the errors and the positions of the model of this file.

#[path = "../programs/compiled.rs"]
mod compiled;

use std::fmt::Write as _;

use compiled::compiled;
use rt_abi::num_format::to_string;
use rtc_codegen_harness::Program;

const PROGRAM: &str = include_str!("../programs/reader.ts");
/// How many methods the program knows.
const METHODS: u8 = 24;
/// The most calls of an input: more of them find nothing new.
const MOST_CALLS: usize = 64;

/// The hexadecimal digits of `bytes`.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// What the program says of the calls of `methods` on `frame`.
fn told(program: &Program, methods: &[u8], frame: &[u8]) -> String {
    program.call_with("fuzz", [&hex(methods), &hex(frame)])
}

/// The code of the error of a read.
type Read<T> = Result<T, &'static str>;

const PAST_END: &str = "ERR_UNEXPECTED_END";
const OUT_OF_RANGE: &str = "ERR_INDEX_RANGE";

/// The reader as the contract says it is.
struct Model<'a> {
    frame: &'a [u8],
    at: usize,
}

impl<'a> Model<'a> {
    fn left(&self) -> usize {
        self.frame.len() - self.at
    }

    fn take(&mut self, count: i8) -> Read<&'a [u8]> {
        let count = usize::try_from(count).map_err(|_| OUT_OF_RANGE)?;
        let taken = self.frame.get(self.at..self.at + count).ok_or(PAST_END)?;
        self.at += count;
        Ok(taken)
    }

    /// The bytes of a number, the lowest first.
    fn number<const N: usize>(&mut self, big: bool) -> Read<[u8; N]> {
        let taken = self.take(i8::try_from(N).expect("a width"))?;
        let mut bytes: [u8; N] = taken.try_into().expect("the width");
        if big {
            bytes.reverse();
        }
        Ok(bytes)
    }

    fn variable(&mut self) -> Read<u64> {
        let mut value = 0;
        for (place, byte) in self.frame[self.at..].iter().enumerate() {
            if place == 9 && *byte > 1 {
                return Err("ERR_INT_RANGE");
            }
            value |= u64::from(byte & 127) << (7 * place);
            if *byte < 128 {
                self.at += place + 1;
                return Ok(value);
            }
        }
        Err(PAST_END)
    }

    fn call(&mut self, method: u8, count: i8) -> Read<String> {
        let big = method % 2 == 1;
        Ok(match method {
            0 => self.take(1)?[0].to_string(),
            1 => self.take(1)?[0].cast_signed().to_string(),
            2 | 3 => u16::from_le_bytes(self.number(big)?).to_string(),
            4 | 5 => i16::from_le_bytes(self.number(big)?).to_string(),
            6 | 7 => u32::from_le_bytes(self.number(big)?).to_string(),
            8 | 9 => i32::from_le_bytes(self.number(big)?).to_string(),
            10 | 11 => u64::from_le_bytes(self.number(big)?).to_string(),
            12 | 13 => i64::from_le_bytes(self.number(big)?).to_string(),
            14 | 15 => to_string(f64::from(f32::from_le_bytes(self.number(big)?))),
            16 | 17 => to_string(f64::from_le_bytes(self.number(big)?)),
            18 => self.variable()?.to_string(),
            19 => {
                let bits = self.variable()?;
                ((bits >> 1).cast_signed() ^ -(bits & 1).cast_signed()).to_string()
            }
            20 => hex(self.take(count)?),
            21 => String::from_utf8_lossy(self.take(count)?).into_owned(),
            22 => self.take(count).map(|_| String::new())?,
            _ => {
                let place = usize::try_from(count).ok().filter(|place| *place <= self.frame.len());
                self.at = place.ok_or(OUT_OF_RANGE)?;
                String::new()
            }
        })
    }
}

/// What the program has to say.
fn expected(methods: &[u8], frame: &[u8]) -> String {
    let mut model = Model { frame, at: 0 };
    let calls = methods.chunks_exact(2).map(|call| {
        let result = model.call(call[0], call[1].cast_signed()).unwrap_or_else(str::to_owned);
        format!("{result} @{}+{}", model.at, model.left())
    });
    calls.collect::<Vec<_>>().join("\n")
}

thread_local! {
    /// The process has one program, on the thread that fuzzes.
    static COMPILED: Program = compiled(PROGRAM);
}

/// Compiles the program, which is no time of an input.
pub fn prepare() {
    COMPILED.with(|_| ());
}

/// Checks the input: how many calls there are, two bytes for each one, and the frame.
pub fn fuzz(data: &[u8]) {
    let Some((calls, rest)) = data.split_first() else { return };
    let calls = (usize::from(*calls) % (MOST_CALLS + 1)).min(rest.len() / 2);
    let (methods, frame) = rest.split_at(calls * 2);
    let mut methods = methods.to_vec();
    methods.iter_mut().step_by(2).for_each(|method| *method %= METHODS);
    COMPILED.with(|program| assert_eq!(told(program, &methods, frame), expected(&methods, frame)));
}
