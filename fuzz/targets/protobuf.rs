//! crates: rt-abi, rt-tz, rtc-analysis, rtc-codegen-common, rtc-codegen-cranelift, rtc-codegen-harness, rtc-ir, rtc-lower, rtc-resolve, rtc-types
//! `protobuf` of `rt:encoding` (027 FR-001, FR-005, T008): `fuzz/programs/protobuf.ts`, compiled once in the process,
//! refuses the bytes that the model of this file refuses, and writes the message that the other ones are, with the
//! unknown fields after the others.

#[path = "../programs/compiled.rs"]
mod compiled;

use std::fmt::Write as _;

use compiled::compiled;
use rtc_codegen_harness::Program;

const REFUSED: &str = "ERR_PROTOBUF";
/// What the program says of a message with more levels than a validator takes.
const TOO_DEEP: &str = "too deep";
const MOST_LEVELS: usize = 64;
const VARINT: u64 = 0;
const FIXED64: u64 = 1;
const LENGTH: u64 = 2;
const FIXED32: u64 = 5;

/// The message of the program.
#[derive(Default)]
struct Tree {
    a: i32,
    b: i64,
    c: u32,
    d: f64,
    e: String,
    f: Vec<u8>,
    g: Vec<u32>,
    h: Vec<u64>,
    i: Vec<(i32, String)>,
    j: Option<Box<Tree>>,
    k: Option<Choice>,
    n: Option<f32>,
    o: Vec<Tree>,
    p: Vec<(String, Tree)>,
    kept: Vec<u8>,
}

enum Choice {
    Boolean(bool),
    Tree(Box<Tree>),
}

type Rest<'d, 'r> = &'r mut &'d [u8];

fn take<'d>(rest: Rest<'d, '_>, count: usize) -> Option<&'d [u8]> {
    let (taken, after) = rest.split_at_checked(count)?;
    *rest = after;
    Some(taken)
}

/// The low 64 bits of an integer of up to ten bytes.
fn varint(rest: Rest<'_, '_>) -> Option<u64> {
    let mut value = 0;
    for place in 0..10 {
        let byte = u64::from(take(rest, 1)?[0]);
        value |= (byte & 127) << (7 * place);
        if byte < 128 {
            return Some(value);
        }
    }
    None
}

fn block<'d>(rest: Rest<'d, '_>) -> Option<&'d [u8]> {
    let length = usize::try_from(varint(rest)?).ok()?;
    take(rest, length)
}

fn text(rest: Rest<'_, '_>) -> Option<String> {
    String::from_utf8(block(rest)?.to_vec()).ok()
}

fn tag(rest: Rest<'_, '_>) -> Option<(u64, u64)> {
    let tag = varint(rest)?;
    (1..=536_870_911).contains(&(tag >> 3)).then_some((tag >> 3, tag & 7))
}

fn skip(rest: Rest<'_, '_>, number: u64, wire: u64, level: usize) -> Option<()> {
    match wire {
        VARINT => drop(varint(rest)?),
        FIXED64 => drop(take(rest, 8)?),
        LENGTH => drop(block(rest)?),
        FIXED32 => drop(take(rest, 4)?),
        3 if level < MOST_LEVELS => loop {
            match tag(rest)? {
                (other, 4) => return (other == number).then_some(()),
                (inside, wire) => skip(rest, inside, wire, level + 1)?,
            }
        },
        _ => return None,
    }
    Some(())
}

/// The value of a key stays in the place of its first entry.
fn put<K: PartialEq, V>(entries: &mut Vec<(K, V)>, key: K, value: V) {
    match entries.iter_mut().find(|(known, _)| *known == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key, value)),
    }
}

impl Tree {
    fn read(&mut self, mut data: &[u8], level: usize) -> Option<()> {
        let level = Some(level + 1).filter(|level| *level <= MOST_LEVELS)?;
        let rest = &mut data;
        while !rest.is_empty() {
            let start = *rest;
            let (number, wire) = tag(rest)?;
            if !self.field(rest, number, wire, level)? {
                skip(rest, number, wire, 0)?;
                self.kept.extend(&start[..start.len() - rest.len()]);
            }
        }
        Some(())
    }

    /// Reads a field, and says whether the message has it with that type.
    fn field(&mut self, rest: Rest<'_, '_>, number: u64, wire: u64, level: usize) -> Option<bool> {
        match (number, wire) {
            (1, VARINT) => self.a = varint(rest)? as i32,
            (2, VARINT) => {
                let bits = varint(rest)?;
                self.b = (bits >> 1).cast_signed() ^ -(bits & 1).cast_signed();
            }
            (3, FIXED32) => self.c = u32::from_le_bytes(take(rest, 4)?.try_into().ok()?),
            (4, FIXED64) => self.d = f64::from_le_bytes(take(rest, 8)?.try_into().ok()?),
            (5, LENGTH) => self.e = text(rest)?,
            (6, LENGTH) => self.f = block(rest)?.to_vec(),
            (7, VARINT) => self.g.push(varint(rest)? as u32),
            (7, LENGTH) => {
                let mut inside = block(rest)?;
                while !inside.is_empty() {
                    self.g.push(varint(&mut inside)? as u32);
                }
            }
            (8, VARINT) => self.h.push(varint(rest)?),
            (8, LENGTH) => {
                let mut inside = block(rest)?;
                while !inside.is_empty() {
                    self.h.push(varint(&mut inside)?);
                }
            }
            (9, LENGTH) => self.number_entry(block(rest)?)?,
            (10, LENGTH) => self.j.get_or_insert_default().read(block(rest)?, level)?,
            (11, VARINT) => self.k = Some(Choice::Boolean(varint(rest)? != 0)),
            (12, LENGTH) => {
                let mut tree = match self.k.take() {
                    Some(Choice::Tree(tree)) => tree,
                    _ => Box::default(),
                };
                tree.read(block(rest)?, level)?;
                self.k = Some(Choice::Tree(tree));
            }
            (13, FIXED32) => self.n = Some(f32::from_le_bytes(take(rest, 4)?.try_into().ok()?)),
            (14, LENGTH) => {
                let mut tree = Self::default();
                tree.read(block(rest)?, level)?;
                self.o.push(tree);
            }
            (15, LENGTH) => self.tree_entry(block(rest)?, level)?,
            _ => return Some(false),
        }
        Some(true)
    }

    fn number_entry(&mut self, mut inside: &[u8]) -> Option<()> {
        let rest = &mut inside;
        let (mut key, mut value) = (0, String::new());
        while !rest.is_empty() {
            match tag(rest)? {
                (1, VARINT) => key = varint(rest)? as i32,
                (2, LENGTH) => value = text(rest)?,
                (number, wire) => skip(rest, number, wire, 0)?,
            }
        }
        put(&mut self.i, key, value);
        Some(())
    }

    fn tree_entry(&mut self, mut inside: &[u8], level: usize) -> Option<()> {
        let rest = &mut inside;
        let (mut key, mut value) = (String::new(), Self::default());
        while !rest.is_empty() {
            match tag(rest)? {
                (1, LENGTH) => key = text(rest)?,
                (2, LENGTH) => value.read(block(rest)?, level)?,
                (number, wire) => skip(rest, number, wire, 0)?,
            }
        }
        put(&mut self.p, key, value);
        Some(())
    }

    /// How many levels of objects and lists there are down to the deepest one, for a message at `level`. The validator
    /// counts the empty lists too.
    fn deepest(&self, level: usize) -> usize {
        let alone = self.j.as_deref().into_iter().chain(match &self.k {
            Some(Choice::Tree(tree)) => Some(&**tree),
            _ => None,
        });
        let inside = alone
            .map(|tree| tree.deepest(level + 1))
            .chain(self.o.iter().map(|tree| tree.deepest(level + 2)))
            .chain(self.p.iter().map(|(_, tree)| tree.deepest(level + 3)));
        inside.max().unwrap_or(0).max(level + if self.i.is_empty() { 1 } else { 2 })
    }

    fn written(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.a != 0 {
            whole(&mut out, 1, i64::from(self.a).cast_unsigned());
        }
        if self.b != 0 {
            whole(&mut out, 2, (self.b << 1 ^ self.b >> 63).cast_unsigned());
        }
        if self.c != 0 {
            put_varint(&mut out, 3 << 3 | FIXED32);
            out.extend(self.c.to_le_bytes());
        }
        if self.d.to_bits() != 0 {
            put_varint(&mut out, 4 << 3 | FIXED64);
            let bits = if self.d.is_nan() { 0x7ff8_0000_0000_0000 } else { self.d.to_bits() };
            out.extend(bits.to_le_bytes());
        }
        if !self.e.is_empty() {
            long(&mut out, 5, self.e.as_bytes());
        }
        if !self.f.is_empty() {
            long(&mut out, 6, &self.f);
        }
        if !self.g.is_empty() {
            let mut inside = Vec::new();
            self.g.iter().for_each(|value| put_varint(&mut inside, u64::from(*value)));
            long(&mut out, 7, &inside);
        }
        self.h.iter().for_each(|value| whole(&mut out, 8, *value));
        for (key, value) in &self.i {
            let mut entry = Vec::new();
            whole(&mut entry, 1, i64::from(*key).cast_unsigned());
            long(&mut entry, 2, value.as_bytes());
            long(&mut out, 9, &entry);
        }
        if let Some(tree) = &self.j {
            long(&mut out, 10, &tree.written());
        }
        match &self.k {
            Some(Choice::Boolean(value)) => whole(&mut out, 11, u64::from(*value)),
            Some(Choice::Tree(tree)) => long(&mut out, 12, &tree.written()),
            None => {}
        }
        if let Some(value) = self.n {
            put_varint(&mut out, 13 << 3 | FIXED32);
            let bits = if value.is_nan() { 0x7fc0_0000 } else { value.to_bits() };
            out.extend(bits.to_le_bytes());
        }
        self.o.iter().for_each(|tree| long(&mut out, 14, &tree.written()));
        for (key, value) in &self.p {
            let mut entry = Vec::new();
            long(&mut entry, 1, key.as_bytes());
            long(&mut entry, 2, &value.written());
            long(&mut out, 15, &entry);
        }
        out.extend(&self.kept);
        out
    }
}

fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    while value > 127 {
        out.push((value & 127 | 128) as u8);
        value >>= 7;
    }
    out.push(value as u8);
}

fn whole(out: &mut Vec<u8>, number: u64, value: u64) {
    put_varint(out, number << 3 | VARINT);
    put_varint(out, value);
}

fn long(out: &mut Vec<u8>, number: u64, bytes: &[u8]) {
    put_varint(out, number << 3 | LENGTH);
    put_varint(out, bytes.len() as u64);
    out.extend(bytes);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("a text");
        text
    })
}

thread_local! {
    /// The process has one program, on the thread that fuzzes.
    static COMPILED: Program = compiled(include_str!("../programs/protobuf.ts"));
}

/// Compiles the program.
pub fn prepare() {
    COMPILED.with(|_| ());
}

/// Checks the input, which is the bytes of a message.
pub fn fuzz(data: &[u8]) {
    let mut tree = Tree::default();
    let expected = match tree.read(data, 0) {
        None => REFUSED.to_owned(),
        Some(()) if tree.deepest(1) > MOST_LEVELS => TOO_DEEP.to_owned(),
        Some(()) => hex(&tree.written()),
    };
    let text = hex(data);
    COMPILED.with(|program| assert_eq!(program.call_with("fuzz", ["", text.as_str()]), expected));
}
