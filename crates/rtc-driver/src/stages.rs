//! From a checked program to its objects.
//!
//! The analysis and the lowering run in every build: they need the whole program. The IR they give for a module already
//! holds what the rest of the program decides about it, such as the calls that are inlined or resolved, so that IR and the
//! options are the key of its object.

use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::time::Instant;

use rt_abi::ABI_VERSION;
use rtc_analysis::analyze;
use rtc_analysis::model::Node;
use rtc_analysis::parallel::in_parallel_by_size;
use rtc_cache::{Found, Inputs, Key, Kind, Store};
use rtc_codegen_common::backend::{Backend, BuildMode, CodegenError, CodegenOptions, ObjectFile};
use rtc_codegen_common::rt_lines;
use rtc_comptime::find::find;
use rtc_ir::printer::print;
use rtc_lower::coverage::Counted;
use rtc_lower::{
    ComptimeCall, Evaluated, Unsupported, async_sm, frames, inline, lower_with, module_functions, module_numbers,
    preempt, stack_check, unread,
};
use rtc_types::ir::{Program, ServerFunction};
use rtc_types::{APPLICATION, File};

use crate::timings::{ModuleTime, Stage, Timings};
use crate::workers::Threads;

/// A cache that every project of the user shares, for the modules of one package.
#[derive(Debug)]
pub struct Shared {
    /// The start of the names of the modules: `rt:` for the standard library, and the name and a `/` for a package.
    pub prefix: String,
    /// Their cache.
    pub store: Store,
}

/// How the programs of a command are compiled.
#[derive(Clone, Copy)]
pub struct Driver<'a> {
    /// The code generator.
    pub backend: &'a (dyn Backend + Sync),
    /// The cache of the project; without one, every module is compiled.
    pub store: Option<&'a Store>,
    /// The caches that every project of the user shares; the modules of none of them go to the one of the project.
    pub shared: &'a [Shared],
    /// The options of the build.
    pub options: &'a CodegenOptions,
    /// The version of the toolchain.
    pub toolchain: &'a str,
    /// Whether the program counts the places that it goes through.
    pub coverage: bool,
    /// The package whose exports are all compiled, also those that the program does not use.
    pub kept: Option<&'a str>,
}

/// The objects of a program.
#[derive(Debug)]
pub struct Built {
    /// One per module, in the order of the program, then the program object and the table of lines.
    pub objects: Vec<ObjectFile>,
    /// How long it took.
    pub timings: Timings,
    /// The entries of the cache whose content was not the one written. They were made again; the command warns of them.
    pub damaged: Vec<PathBuf>,
    /// Why the cache could not keep an object, when it could not. The objects are right; the command warns of it.
    pub unwritten: Option<io::Error>,
}

/// The IR of a program.
#[derive(Clone, Debug)]
pub struct Lowered {
    /// The program, with its preemption points and the checks of its stack.
    pub program: rtc_ir::Program,
    /// The functions that give what its calls of `comptime` give, which the build runs before it compiles the program.
    pub evaluated: Vec<Evaluated>,
    /// The time zones that it can name, or nothing when it can name any ([`crate::zones`]).
    pub zones: Option<BTreeSet<String>>,
    /// The section with its server functions ([`functions`]).
    pub functions: String,
    /// Whether its servers are only those that its code starts.
    pub serves_in_code: bool,
    /// How long it took.
    pub timings: Timings,
}

/// A route whose pages the build makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageRoute {
    /// The number of its functions in the router.
    pub number: usize,
    /// The export that asks for them, where their errors are.
    pub node: Node,
}

impl PageRoute {
    /// The names of the function that starts to make them and of the one that gives them.
    fn names(&self) -> [String; 2] {
        ["start", "take"].map(|name| format!("{name}${}", self.number))
    }

    fn evaluated(&self) -> Evaluated {
        let [start, function] = self.names().map(|name| format!("{APPLICATION}#{name}"));
        Evaluated { node: self.node, function, is_copied: false, is_schema: false, start: Some(start) }
    }
}

/// The functions of the router that the build calls for `pages`.
fn started(program: &Program, pages: &[PageRoute]) -> Vec<(usize, String)> {
    let router = program.modules.iter().find(|module| module.name == APPLICATION);
    let names = pages.iter().flat_map(PageRoute::names);
    router.map(|router| names.map(|name| (router.file, name)).collect()).unwrap_or_default()
}

/// What the modules of `package` export.
fn exports(program: &Program, package: &str) -> Vec<(usize, String)> {
    let of_package = |name: &str| name.strip_prefix(package).is_some_and(|rest| rest.starts_with('/'));
    let modules = program.modules.iter().filter(|module| of_package(&module.name));
    modules.flat_map(|module| module.export_symbols.iter().map(|(name, _)| (module.file, name.clone()))).collect()
}

/// `.rt_fn`: a line for each server function with its name in the URL, its kind, its file and its export, with tabs
/// between them. Empty without any.
#[must_use]
pub fn functions(program: &Program) -> String {
    let all = program.functions.iter().flat_map(|functions| &functions.all);
    let line = |ServerFunction { file, export, name, kind, .. }: &ServerFunction| {
        let module = program.module(*file).map_or("", |module| &module.name);
        format!("{name}\t{}\t{module}\t{export}\n", kind.name())
    };
    all.map(line).collect()
}

/// Why a program has no objects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// It uses something that the compiler does not compile yet, each at its place.
    Unsupported(Vec<Unsupported>),
    /// The code generator refuses a module.
    Codegen(CodegenError),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(all) => {
                let what: Vec<&str> = all.iter().map(|one| &*one.what).collect();
                write!(f, "not compiled yet: {}", what.join(", "))
            }
            Self::Codegen(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for BuildError {}

/// An object and where it came from.
struct Made {
    object: ObjectFile,
    time: ModuleTime,
    damaged: Option<PathBuf>,
    unwritten: Option<io::Error>,
}

impl Driver<'_> {
    /// Lowers a program as [`Self::lower_with_pages`] does, without pages that the build makes.
    ///
    /// # Errors
    ///
    /// Something in the program that is not compiled.
    pub fn lower(
        &self,
        program: &Program,
        files: &[File<'_>],
        handlers: Vec<(usize, String)>,
    ) -> Result<Lowered, BuildError> {
        self.lower_with_pages(program, files, (handlers, &[]))
    }

    /// Lowers `program`, the checked program of `files`, which has no errors. `handlers` are the exports that the server
    /// calls, and `pages` the routes whose pages the build makes.
    ///
    /// # Errors
    ///
    /// Something in the program that is not compiled.
    pub fn lower_with_pages(
        &self,
        program: &Program,
        files: &[File<'_>],
        (handlers, pages): (Vec<(usize, String)>, &[PageRoute]),
    ) -> Result<Lowered, BuildError> {
        let workers = Threads(self.options.workers);
        let mut timings = Timings::default();
        let release = self.options.mode == BuildMode::Release;
        let mut started = started(program, pages);
        started.extend(self.kept.into_iter().flat_map(|package| exports(program, package)));
        let options = rtc_analysis::Options { handlers, started, debugger: !release, ..Default::default() };
        let analysis = timings.stage(Stage::Analysis, || analyze(program, &options, &workers));
        let sites = find(&analysis.model);
        let calls: Vec<ComptimeCall> =
            sites.iter().map(|site| ComptimeCall { node: site.node, constant: site.constant }).collect();
        let coverage = if self.coverage { Counted::Program } else { Counted::Nothing };
        let options = rtc_lower::Options { release, coverage, runs: !pages.is_empty() };
        let lowered = timings.stage(Stage::Lowering, || {
            let mut lowered = lower_with(analysis, files, options, (&calls, &workers));
            if lowered.unsupported.is_empty() {
                if release {
                    module_functions::run(&mut lowered.program, &mut lowered.inlined);
                }
                inline::run_with(&mut lowered.program, &lowered.inlined, &workers);
                if release {
                    module_numbers::run(&mut lowered.program);
                    unread::run(&mut lowered.program);
                }
                frames::run_with(&mut lowered.program, &workers);
                async_sm::split_with(&mut lowered.program, &workers);
                preempt::add_with(&mut lowered.program, &workers);
                stack_check::add(&mut lowered.program);
            }
            lowered
        });
        if !lowered.unsupported.is_empty() {
            return Err(BuildError::Unsupported(lowered.unsupported));
        }
        Ok(Lowered {
            program: lowered.program,
            evaluated: lowered.evaluated.into_iter().chain(pages.iter().map(PageRoute::evaluated)).collect(),
            zones: None,
            functions: functions(program),
            serves_in_code: program.serves_in_code,
            timings,
        })
    }

    /// Compiles a program, or takes its objects from the cache.
    ///
    /// # Errors
    ///
    /// What the code generator refuses.
    pub fn compile(&self, lowered: Lowered) -> Result<Built, BuildError> {
        let Lowered { program, mut timings, .. } = lowered;
        if let Some(settings) = self.backend.whole() {
            return self.whole(&program, settings, timings).map_err(BuildError::Codegen);
        }
        let made = timings.stage(Stage::Code, || self.objects(&program));
        let mut built = Built { objects: Vec::new(), timings, damaged: Vec::new(), unwritten: None };
        for made in made.map_err(BuildError::Codegen)? {
            built.objects.push(made.object);
            built.timings.modules.push(made.time);
            built.damaged.extend(made.damaged);
            built.unwritten = built.unwritten.or(made.unwritten);
        }
        let fragments: Vec<_> = built.objects.iter().map(|object| &object.lines).collect();
        let lines = rt_lines::object(&fragments, self.options.target).map_err(BuildError::Codegen)?;
        built.objects.push(lines);
        Ok(built)
    }

    /// Compiles a program with a back end that takes it as one. The cache keeps its objects together; `settings` is what the
    /// back end says of itself.
    fn whole(&self, program: &rtc_ir::Program, settings: Vec<u8>, mut timings: Timings) -> Result<Built, CodegenError> {
        const NAME: &str = "@whole";
        let compile = || {
            let objects = self.backend.compile_program(program, self.options)?;
            let bytes = joined(objects.iter().map(ObjectFile::encode));
            Ok(ObjectFile { name: NAME.to_owned(), bytes, ..ObjectFile::default() })
        };
        let made = timings.stage(Stage::Code, || {
            let modules = program.modules.iter().map(|module| print(module).into_bytes());
            let parts = modules.chain([settings, described(program)]);
            self.object(NAME, self.key("whole", &joined(parts)), compile)
        })?;
        let objects = split(&made.object.bytes).and_then(|parts| parts.into_iter().map(ObjectFile::decode).collect());
        let objects = objects.ok_or_else(|| CodegenError::new(NAME, "the objects in the cache are cut short"))?;
        timings.modules.push(made.time);
        Ok(Built { objects, timings, damaged: made.damaged.into_iter().collect(), unwritten: made.unwritten })
    }

    /// The object of each module and the program object.
    fn objects(&self, program: &rtc_ir::Program) -> Result<Vec<Made>, CodegenError> {
        let modules = &program.modules;
        let sizes: Vec<usize> = modules.iter().map(rtc_ir::Module::size).collect();
        let made = in_parallel_by_size(&Threads(self.options.workers), &sizes, |index| {
            let module = &modules[index];
            let compile = || self.backend.compile_module(module, self.options);
            self.object(&module.name, self.key("module", print(module).as_bytes()), compile)
        });
        let mut made = made.into_iter().collect::<Result<Vec<_>, _>>()?;
        let types: Vec<_> = made.iter().map(|made| &made.object.types).collect();
        let parts = types.iter().map(|types| types.encode()).chain([described(program)]);
        let compile = || self.backend.compile_program_object(&types, program, self.options);
        let last = self.object("@program", self.key("program", &joined(parts)), compile)?;
        made.push(last);
        Ok(made)
    }

    fn key(&self, stage: &str, module: &[u8]) -> Key {
        let CodegenOptions { target, cpu, mode, workers: _ } = self.options;
        let processor = self.backend.processor(self.options);
        let options = [
            ("backend", self.backend.name()),
            ("target", target.name()),
            ("cpu", cpu),
            ("processor", &processor),
            ("mode", mode.name()),
        ];
        Inputs { toolchain: self.toolchain, abi: ABI_VERSION, module, options: &options, ..Inputs::default() }
            .key(stage)
    }

    /// An object from the cache, or what `compile` gives, which the cache keeps.
    fn object(
        &self,
        name: &str,
        key: Key,
        compile: impl FnOnce() -> Result<ObjectFile, CodegenError>,
    ) -> Result<Made, CodegenError> {
        let start = Instant::now();
        let store = self
            .shared
            .iter()
            .find(|shared| name.starts_with(&shared.prefix))
            .map(|shared| &shared.store)
            .or(self.store);
        let kind = Kind::Object { backend: self.backend.name(), target: self.options.target.name() };
        let time = |cached| ModuleTime { name: name.to_owned(), cached, time: start.elapsed() };
        let found = store.map_or(Found::Missing, |store| store.get(kind, &key));
        let damaged = match found {
            Found::Entry(bytes) => {
                if let Some(object) = ObjectFile::decode(&bytes) {
                    return Ok(Made { object, time: time(true), damaged: None, unwritten: None });
                }
                store.map(|store| store.path(kind, &key))
            }
            Found::Damaged(path) => Some(path),
            Found::Missing => None,
        };
        let object = compile()?;
        let unwritten = store.and_then(|store| store.put(kind, &key, &object.encode()).err());
        Ok(Made { object, time: time(false), damaged, unwritten })
    }
}

/// What a program has besides its modules.
fn described(program: &rtc_ir::Program) -> Vec<u8> {
    format!("{:?} {:?} {:?}", program.initializers, program.handler, program.settings).into_bytes()
}

/// The parts that [`joined`] put together; `None` when they are cut.
fn split(mut bytes: &[u8]) -> Option<Vec<&[u8]>> {
    let mut parts = Vec::new();
    while let Some((size, rest)) = bytes.split_first_chunk() {
        let (part, rest) = rest.split_at_checked(usize::try_from(u64::from_le_bytes(*size)).ok()?)?;
        parts.push(part);
        bytes = rest;
    }
    bytes.is_empty().then_some(parts)
}

/// The parts one after another, each with its length before it.
fn joined(parts: impl Iterator<Item = Vec<u8>>) -> Vec<u8> {
    parts.fold(Vec::new(), |mut all, part| {
        all.extend_from_slice(&(part.len() as u64).to_le_bytes());
        all.extend_from_slice(&part);
        all
    })
}
