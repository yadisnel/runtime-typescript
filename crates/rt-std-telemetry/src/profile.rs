//! A profile in the format of `pprof` (FR-013): the messages of `profile.proto`, in gzip.

use std::collections::HashMap;
use std::hash::Hash;

use rt_deflate::gzip::compress;

use crate::otlp::Fields;

/// The name of what no line of the source is of: the runtime, and what it is made with.
const NATIVE: &str = "<native>";
const LEVEL: u8 = 6;
const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// A stack that a core was in, the innermost address first.
#[derive(Clone, Copy, Debug)]
pub struct Stack<'a> {
    /// The core.
    pub core: u32,
    /// The addresses of its instructions.
    pub addresses: &'a [usize],
    /// How many samples found it.
    pub count: u64,
}

/// A line of the source where an address is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line<'a> {
    /// The function.
    pub function: &'a str,
    /// Its file.
    pub file: &'a str,
    /// The line, from 1.
    pub line: u32,
}

/// When a profile was made, and how.
#[derive(Clone, Copy, Debug)]
pub struct Taken {
    /// Its start in nanoseconds since the epoch.
    pub start: u64,
    /// How many nanoseconds it took.
    pub nanos: u64,
    /// The samples of each second of a core.
    pub hertz: u64,
}

/// Gives numbers, from 1, to values that are different.
struct Numbers<K>(HashMap<K, u64>);

impl<K: Eq + Hash> Numbers<K> {
    /// The number of `key`, and whether it is new.
    fn of(&mut self, key: K) -> (u64, bool) {
        let next = self.0.len() as u64 + 1;
        let number = *self.0.entry(key).or_insert(next);
        (number, number == next)
    }
}

/// The message, whose tables grow with its samples.
struct Profile<'a> {
    message: Fields,
    /// The texts, whose number 0 is the empty one.
    texts: Vec<&'a str>,
    text_numbers: HashMap<&'a str, u64>,
    functions: Numbers<(&'a str, &'a str)>,
    /// The places, by their address; all that is native is one.
    places: Numbers<Option<usize>>,
}

impl<'a> Profile<'a> {
    fn text(&mut self, text: &'a str) -> u64 {
        let next = self.texts.len() as u64;
        let number = *self.text_numbers.entry(text).or_insert(next);
        if number == next {
            self.texts.push(text);
        }
        number
    }

    /// Writes a `ValueType` in `field`.
    fn kind(&mut self, field: u32, name: &'a str, unit: &'a str) {
        let (name, unit) = (self.text(name), self.text(unit));
        self.message.message(field, |kind| {
            kind.number(1, name);
            kind.number(2, unit);
        });
    }

    fn function(&mut self, name: &'a str, file: &'a str) -> u64 {
        let (id, is_new) = self.functions.of((name, file));
        if is_new {
            let (name, file) = (self.text(name), self.text(file));
            self.message.message(5, |function| {
                function.number(1, id);
                function.number(2, name);
                function.number(3, name);
                function.number(4, file);
            });
        }
        id
    }

    /// The `Location` of `address`, whose lines go from the innermost function of those that are inlined there.
    fn place(&mut self, address: usize, lines: &[Line<'a>]) -> u64 {
        let is_native = lines.is_empty();
        let (id, is_new) = self.places.of((!is_native).then_some(address));
        if is_new {
            let native = [Line { function: NATIVE, file: "", line: 0 }];
            let lines = if is_native { native.as_slice() } else { lines };
            let lines: Vec<(u64, u32)> =
                lines.iter().map(|line| (self.function(line.function, line.file), line.line)).collect();
            self.message.message(4, |place| {
                place.number(1, id);
                if !is_native {
                    place.number(3, address as u64);
                }
                for (function, line) in lines {
                    place.message(4, |fields| {
                        fields.number(1, function);
                        fields.number(2, line.into());
                    });
                }
            });
        }
        id
    }

    fn sample(&mut self, stack: Stack<'_>, period: u64, lines: impl Fn(usize) -> Vec<Line<'a>>) {
        let mut places = Vec::new();
        for address in stack.addresses {
            let place = self.place(*address, &lines(*address));
            // The calls of native code from native code are one.
            if places.last() != Some(&place) {
                places.push(place);
            }
        }
        let core = self.text("core");
        self.message.message(2, |sample| {
            for place in places {
                sample.number(1, place);
            }
            sample.number(2, stack.count);
            sample.number(2, stack.count * period);
            sample.message(3, |label| {
                label.number(1, core);
                label.number(3, stack.core.into());
            });
        });
    }
}

/// The profile of `stacks`; `lines` gives those of an address, and none for native code.
#[must_use]
pub fn pprof<'a>(stacks: &[Stack<'_>], taken: Taken, lines: impl Fn(usize) -> Vec<Line<'a>>) -> Vec<u8> {
    let period = NANOS_PER_SECOND / taken.hertz.max(1);
    let mut profile = Profile {
        message: Fields::default(),
        texts: vec![""],
        text_numbers: HashMap::from([("", 0)]),
        functions: Numbers(HashMap::new()),
        places: Numbers(HashMap::new()),
    };
    profile.kind(1, "samples", "count");
    profile.kind(1, "cpu", "nanoseconds");
    for stack in stacks {
        profile.sample(*stack, period, &lines);
    }
    profile.message.number(9, taken.start);
    profile.message.number(10, taken.nanos);
    profile.kind(11, "cpu", "nanoseconds");
    profile.message.number(12, period);
    for text in std::mem::take(&mut profile.texts) {
        profile.message.always(6, text.as_bytes());
    }
    compress(&profile.message.0, LEVEL)
}
