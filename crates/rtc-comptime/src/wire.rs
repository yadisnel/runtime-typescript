//! What the build and the program that evaluates its calls of `comptime` say to each other: the build writes
//! a request in the standard input of that program, which writes an answer in its standard output and nothing else.
//! What the functions print goes to the standard error, so none of it is ever read as an answer.

use std::time::Duration;

use rtc_codegen_common::backend::CodegenError;
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::{Initializers, Module, Program};

use crate::worker::{Answer, Evaluation, Failure, Reason, Results};
use crate::world::{Denied, Read, World};

/// What the build asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The part of the program that the functions need.
    pub program: Program,
    /// The functions.
    pub evaluations: Vec<Evaluation>,
    /// The bytes that their objects can take.
    pub heap: u64,
    /// What the functions can ask for.
    pub world: World,
    /// The section `.rt_locales` that `Intl` reads; empty when the functions do not use it.
    pub locales: Vec<u8>,
}

/// The kinds of initializers, of answers and of denials.
const EACH: u8 = 0;
const WAITING: u8 = 1;
const RESULTS: u8 = 0;
const CODEGEN: u8 = 1;
const THREW: u8 = 2;
const UNFIT: u8 = 3;
const MEMORY: u8 = 4;
const UNCONFINED: u8 = 5;
const TIMED_OUT: u8 = 6;
const BROKEN: u8 = 7;
const DENIED: u8 = 8;
const READ: u8 = 0;
const WRITE: u8 = 1;
const NETWORK: u8 = 2;
const PROCESS: u8 = 3;
const CLOCK: u8 = 4;
const VARYING: u8 = 5;

/// A number takes eight bytes; a text and a list have their length before them. What may be missing is a list.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn number(&mut self, number: u64) {
        self.0.extend(number.to_le_bytes());
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.number(bytes.len() as u64);
        self.0.extend(bytes);
    }

    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    fn list<T>(&mut self, items: &[T], mut write: impl FnMut(&mut Self, &T)) {
        self.number(items.len() as u64);
        for item in items {
            write(self, item);
        }
    }

    fn modules(&mut self, modules: &[Module]) {
        self.list(modules, |out, module| out.text(&print(module)));
    }
}

/// What is left to read.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn number(&mut self) -> Option<u64> {
        let (number, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u64::from_le_bytes(*number))
    }

    fn bytes(&mut self) -> Option<Vec<u8>> {
        let length = usize::try_from(self.number()?).ok()?;
        let (bytes, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(bytes.to_vec())
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?).ok()
    }

    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        // The items are read one by one, so a wrong length ends at the end of the bytes and reserves no memory.
        (0..self.number()?).map(|_| read(self)).collect()
    }

    fn hash(&mut self) -> Option<[u8; 32]> {
        let (hash, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*hash)
    }

    fn modules(&mut self) -> Option<Vec<Module>> {
        self.list(|from| parse(&from.text()?).ok())
    }

    /// `value` when nothing is left.
    fn whole<T>(&self, value: T) -> Option<T> {
        self.0.is_empty().then_some(value)
    }
}

impl Request {
    /// Whether `results` are of this request: a module for each function, which has only that one, and reads of paths
    /// that its functions may know.
    #[must_use]
    pub fn is_answered_by(&self, results: &Results) -> bool {
        let gives = |module: &Module, asked: &Evaluation| {
            module.functions.len() == 1 && module.functions[0].name == asked.function
        };
        results.modules.len() == self.evaluations.len()
            && results.modules.iter().zip(&self.evaluations).all(|(module, asked)| gives(module, asked))
            && results.reads.iter().all(|read| self.world.knows(&read.path))
    }

    /// The request as bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.modules(&self.program.modules);
        match &self.program.initializers {
            Initializers::Each(names) => {
                out.0.push(EACH);
                out.list(names, |out, name| out.text(name));
            }
            Initializers::Waiting(name) => {
                out.0.push(WAITING);
                out.text(name);
            }
        }
        out.list(&self.evaluations, |out, evaluation| {
            out.text(&evaluation.function);
            out.0.push(evaluation.is_copied.into());
            out.list(evaluation.start.as_slice(), |out, start| out.text(start));
        });
        out.number(self.heap);
        out.text(&self.world.root.to_string_lossy());
        out.list(&self.world.patterns, |out, pattern| out.text(pattern));
        out.list(self.world.time.as_slice(), |out, time| out.number(time.cast_unsigned()));
        out.bytes(&self.locales);
        out.0
    }

    /// The request that [`encode`](Self::encode) wrote as `bytes`; none when they are something else.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut from = Reader(bytes);
        let modules = from.modules()?;
        let initializers = match from.byte()? {
            EACH => Initializers::Each(from.list(Reader::text)?),
            WAITING => Initializers::Waiting(from.text()?),
            _ => return None,
        };
        let evaluations = from.list(|from| {
            let (function, is_copied) = (from.text()?, from.byte()? != 0);
            Some(Evaluation { function, is_copied, start: from.list(Reader::text)?.pop() })
        })?;
        let heap = from.number()?;
        let world = World {
            root: from.text()?.into(),
            patterns: from.list(Reader::text)?,
            time: from.list(Reader::number)?.pop().map(u64::cast_signed),
        };
        let locales = from.bytes()?;
        let program = Program { modules, initializers, ..Program::default() };
        let request = Self { program, evaluations, heap, world, locales };
        from.whole(request)
    }
}

fn write_reason(out: &mut Writer, reason: &Reason) {
    let mut said = |kind: u8, text: &str| {
        out.0.push(kind);
        out.text(text);
    };
    match reason {
        Reason::Codegen(error) => {
            said(CODEGEN, &error.place);
            out.text(&error.message);
        }
        Reason::Threw(stack) => said(THREW, stack),
        Reason::Unfit(what) => said(UNFIT, what),
        Reason::Memory => out.0.push(MEMORY),
        Reason::Unconfined(lack) => said(UNCONFINED, lack),
        Reason::TimedOut(limit) => {
            out.0.push(TIMED_OUT);
            out.number(limit.as_millis().try_into().unwrap_or(u64::MAX));
        }
        Reason::Broken(how) => said(BROKEN, how),
        Reason::Denied(denied) => {
            out.0.push(DENIED);
            match denied {
                Denied::Read(path) => {
                    out.0.push(READ);
                    out.text(path);
                }
                Denied::Write => out.0.push(WRITE),
                Denied::Network => out.0.push(NETWORK),
                Denied::Process => out.0.push(PROCESS),
                Denied::Clock => out.0.push(CLOCK),
                Denied::Varying(what) => {
                    out.0.push(VARYING);
                    out.text(what);
                }
            }
        }
    }
}

fn read_reason(from: &mut Reader<'_>, kind: u8) -> Option<Reason> {
    Some(match kind {
        CODEGEN => Reason::Codegen(CodegenError::new(from.text()?, from.text()?)),
        THREW => Reason::Threw(from.text()?),
        UNFIT => Reason::Unfit(from.text()?),
        MEMORY => Reason::Memory,
        UNCONFINED => Reason::Unconfined(from.text()?),
        TIMED_OUT => Reason::TimedOut(Duration::from_millis(from.number()?)),
        BROKEN => Reason::Broken(from.text()?),
        DENIED => Reason::Denied(match from.byte()? {
            READ => Denied::Read(from.text()?),
            WRITE => Denied::Write,
            NETWORK => Denied::Network,
            PROCESS => Denied::Process,
            CLOCK => Denied::Clock,
            VARYING => Denied::Varying(from.text()?),
            _ => return None,
        }),
        _ => return None,
    })
}

impl Results {
    /// The results as bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.modules(&self.modules);
        out.list(&self.reads, |out, read| {
            out.text(&read.path);
            out.0.push(read.is_folder.into());
            out.list(read.hash.as_slice(), |out, hash| out.0.extend(hash));
        });
        out.0
    }

    /// The results that [`encode`](Self::encode) wrote as `bytes`; none when they are something else.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut from = Reader(bytes);
        let modules = from.modules()?;
        let reads = from.list(|from| {
            Some(Read { path: from.text()?, is_folder: from.byte()? != 0, hash: from.list(Reader::hash)?.pop() })
        })?;
        from.whole(Self { modules, reads })
    }
}

/// `answer` as bytes.
#[must_use]
pub fn framed(answer: &Answer) -> Vec<u8> {
    let mut out = Writer::default();
    match answer {
        Ok(results) => {
            out.0.push(RESULTS);
            out.0.extend(results.encode());
        }
        Err(Failure { function, reason }) => {
            write_reason(&mut out, reason);
            out.list(function.as_slice(), |out, function| out.text(function));
        }
    }
    out.0
}

/// The answer that [`framed`] wrote as `bytes`; none when they are something else.
#[must_use]
pub fn answer_of(bytes: &[u8]) -> Option<Answer> {
    let (kind, answer) = bytes.split_first()?;
    if *kind == RESULTS {
        return Some(Ok(Results::decode(answer)?));
    }
    let mut from = Reader(answer);
    let reason = read_reason(&mut from, *kind)?;
    let function = from.list(Reader::text)?.pop();
    from.whole(Err(Failure { function, reason }))
}
