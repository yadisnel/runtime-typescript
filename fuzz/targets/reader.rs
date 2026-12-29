//! crates: rt-abi, rtc-analysis, rtc-codegen-common, rtc-codegen-cranelift, rtc-codegen-harness, rtc-ir, rtc-lower, rtc-resolve, rtc-types
//! `Reader` of `rt:bytes` (024 FR-001, FR-004, T010): `fuzz/programs/reader.ts`, compiled once in the process, reads any
//! bytes with any sequence of its methods, and gives the values, the errors and the positions of the model of this file.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rt_abi::num_format::to_string;
use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_lower::{Options, async_sm, inline, lower, preempt, stack_check};
use rtc_resolve::entries::{Entries, Entry, EntryKind};
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Root};
use rtc_types::{File, Linked, check_linked};

const PROGRAM: &str = include_str!("../programs/reader.ts");
const ENVIRONMENT: &str = include_str!("../../crates/rt-project/templates/new/rt-env.d.ts");
const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
/// Calls the program, whose modules start the first time.
const ENTRY: &str = "module \"@fuzz\"\nfile \"fuzz\"\ndeclare @main.ts#run(str, str) -> str\n\
    runtime rt_program_init() -> ptr safepoint\n\n\
    fn @fuzz(v0: str, v1: str) -> str span(fuzz:1:1) {\nblock0:\n    v2 = call_runtime rt_program_init()\n    \
    v3 = call @main.ts#run(v0, v1)\n    return v3\n}\n";
/// How many methods the program knows.
const METHODS: u8 = 24;
/// The most calls of an input: more of them find nothing new.
const MOST_CALLS: usize = 64;

/// The folder of the repository, from the one that `xtask` writes the crate of the target in.
fn root() -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    folder.ancestors().find(|folder| folder.join("std/rt.toml").is_file()).expect("the repository").to_owned()
}

/// Puts the files of a folder at `to`.
fn insert(files: &mut MemoryProvider, folder: &Path, to: &str) {
    for entry in std::fs::read_dir(folder).expect("a folder of the library") {
        let path = entry.expect("an entry").path();
        let to = format!("{to}/{}", path.file_name().expect("a name").to_string_lossy());
        if path.is_dir() {
            insert(files, &path, &to);
        } else {
            files.insert_file(&to, std::fs::read(&path).expect("a file of the library"));
        }
    }
}

/// The program as a development build has it, which checks what it can.
fn lowered() -> rtc_ir::Program {
    let mut files = MemoryProvider::default();
    insert(&mut files, &root().join("std"), "/toolchain/std");
    files.insert_file("/project/main.ts", PROGRAM.as_bytes().to_vec());
    let context = Context { project: "/project".to_owned(), toolchain: "/toolchain".to_owned(), ..Default::default() };
    let main = Entry { path: "main.ts".to_owned(), kind: EntryKind::Main, patterns: Vec::new() };
    let graph = build(&files, &context, &Entries { entries: vec![main], ..Default::default() });
    let name = |root: &Root, path: &String| if *root == Root::Std { format!("rt:{path}") } else { path.clone() };
    let texts = graph.modules.iter().map(|module| {
        let text = String::from_utf8(module.source.clone()).expect("a text");
        (name(&module.root, &module.path), text)
    });
    let texts: Vec<(String, String)> = texts.collect();
    let inputs: Vec<File<'_>> = texts.iter().map(|(name, text)| File { name, text }).collect();
    let linked = graph.modules.into_iter().zip(&inputs).map(|(module, file)| {
        let imports = module.imports.into_iter().filter_map(|edge| Some((edge.specifier, edge.target?)));
        Linked { file: *file, module: module.program, imports: imports.collect() }
    });
    let checked = check_linked(linked.collect(), ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, []);
    let main = inputs.iter().position(|file| file.name == "main.ts").expect("a main.ts");
    let handlers = vec![(main, "run".to_owned())];
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    let lowered = lower(analysis, &inputs, Options { release: false });
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let mut program = lowered.program;
    inline::run(&mut program, &lowered.inlined);
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    program.modules.push(rtc_ir::parser::parse(ENTRY).expect("the entry"));
    program
}

fn compiled() -> Program {
    let options = CodegenOptions::new(HOST, BuildMode::Development);
    let objects = Cranelift.compile_program(&lowered(), &options).expect("the program compiles");
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    Program::load(&files)
}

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
    static COMPILED: Program = compiled();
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
