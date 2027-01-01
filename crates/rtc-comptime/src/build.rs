//! The calls of `comptime` in a build: those of each package run apart, with what its own
//! `rt.toml` declares, and their results take the place of their code.

use std::collections::BTreeSet;
use std::path::PathBuf;

use rtc_analysis::model::Node;
use rtc_cache::Store;
use rtc_ir::{Initializers, Module, Program};
use rtc_lower::{Evaluated, PREPARE};

use crate::cache;
use crate::embed::{place, read_text, remove, text};
use crate::trim::{Trimmed, trim};
use crate::wire::Request;
use crate::worker::{self, Answer, Evaluation, INTL, Reason, Results};
use crate::world::{Read, World};

/// The project or one of its packages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    /// The folder of its `rt.toml`.
    pub root: PathBuf,
    /// Its `[comptime] read`.
    pub patterns: Vec<String>,
    /// The files of the checked program that are of it.
    pub files: BTreeSet<usize>,
}

/// How a build runs its calls.
#[derive(Clone, Copy)]
pub struct Build<'a> {
    /// The packages, each one after those that it imports.
    pub packages: &'a [Package],
    /// The cache of the project.
    pub store: Option<&'a Store>,
    /// The version of the toolchain.
    pub toolchain: &'a str,
    /// The bytes that the objects of a worker can take.
    pub heap: u64,
    /// `SOURCE_DATE_EPOCH` in milliseconds.
    pub time: Option<i64>,
    /// The section `.rt_locales` of the program.
    pub locales: &'a [u8],
    /// Runs a request in a new process.
    pub run: &'a dyn Fn(&Request) -> Answer,
    /// Gives the fields of the message of a call of `protobuf.schema` for the text of its file, or what is wrong.
    pub schema: &'a dyn Fn(Node, &str) -> Result<String, String>,
}

/// The calls of a package that ran, or whose results were in the cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    /// The calls.
    pub calls: Vec<Node>,
    /// The folder that the paths of `reads` start at.
    pub root: PathBuf,
    /// What they read.
    pub reads: Vec<Read>,
    /// Whether the cache had the results.
    pub is_cached: bool,
    /// What the functions of the pages gave, in the order of their calls.
    pub pages: Vec<String>,
}

/// Why a program has no results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The call; the first one of its package when the failure is of none of them.
    pub node: Node,
    /// What happened.
    pub why: Why,
}

/// What stops a build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The call needs a variable of the program whose declaration the build cannot run.
    Unknown(String),
    /// The worker has no result.
    Failed(Reason),
    /// The text of a schema of Protocol Buffers is wrong.
    Schema(String),
}

impl Build<'_> {
    /// Runs the calls `evaluated` of `program` and puts their results in it.
    ///
    /// # Errors
    ///
    /// The first call without a result.
    pub fn resolve(&self, program: &mut Program, evaluated: &[Evaluated]) -> Result<Vec<Ran>, Refused> {
        let mut removable = BTreeSet::new();
        let mut done = Vec::new();
        for package in self.packages {
            let calls: Vec<&Evaluated> = evaluated.iter().filter(|e| package.files.contains(&e.node.file)).collect();
            if calls.is_empty() {
                continue;
            }
            let (request, removed) = self.request(program, package, &calls)?;
            let (mut results, is_cached) = self.results(&request, &calls)?;
            self.read_schemas(&mut results, &calls)?;
            let pages = pages(&mut results, &calls);
            place(program, &results.modules);
            removable.extend(removed);
            let calls = calls.iter().map(|call| call.node).collect();
            done.push(Ran { calls, root: package.root.clone(), reads: results.reads, is_cached, pages });
        }
        remove(program, &removable, &called(program));
        Ok(done)
    }

    /// Puts the fields of each message in the place of the text of its file.
    fn read_schemas(&self, results: &mut Results, calls: &[&Evaluated]) -> Result<(), Refused> {
        for call in calls.iter().filter(|call| call.is_schema) {
            let of_call = |module: &&mut Module| module.functions.iter().any(|function| function.name == call.function);
            let Some(module) = results.modules.iter_mut().find(of_call) else { continue };
            read_text(module, |text| (self.schema)(call.node, text))
                .map_err(|what| Refused { node: call.node, why: Why::Schema(what) })?;
        }
        Ok(())
    }

    /// What a worker is asked for the calls of `package`, and the functions that only the build may need.
    fn request(
        &self,
        program: &Program,
        package: &Package,
        calls: &[&Evaluated],
    ) -> Result<(Request, BTreeSet<String>), Refused> {
        let names: Vec<&str> = calls.iter().copied().flat_map(functions).collect();
        let Trimmed { program: needed, unknown, changing, removable } = trim(program, &names, PREPARE);
        if !(unknown.is_empty() && changing.is_empty())
            && let Some(refused) = unknown_of(program, calls)
        {
            return Err(refused);
        }
        let evaluation = |call: &&Evaluated| Evaluation {
            function: call.function.clone(),
            is_copied: call.is_copied,
            start: call.start.clone(),
        };
        let world = World { root: package.root.clone(), patterns: package.patterns.clone(), time: self.time };
        let evaluations = calls.iter().map(evaluation).collect();
        let locales = if worker::calls(&needed, INTL) { self.locales.to_vec() } else { Vec::new() };
        Ok((Request { program: needed, evaluations, heap: self.heap, world, locales }, removable))
    }

    /// The results of `request`, and whether the cache had them.
    fn results(&self, request: &Request, calls: &[&Evaluated]) -> Result<(Results, bool), Refused> {
        let kept = self.store.map(|store| (store, cache::key(request, self.toolchain)));
        if let Some(results) = kept.as_ref().and_then(|(store, key)| cache::find(store, key, request)) {
            return Ok((results, true));
        }
        let results = (self.run)(request).map_err(|failure| {
            let call = calls.iter().find(|call| Some(&call.function) == failure.function.as_ref());
            Refused { node: call.unwrap_or(&calls[0]).node, why: Why::Failed(failure.reason) }
        })?;
        if !request.is_answered_by(&results) {
            let reason = Reason::Broken("its answer is of something else".to_owned());
            return Err(Refused { node: calls[0].node, why: Why::Failed(reason) });
        }
        if let Some((store, key)) = kept {
            cache::keep(store, &key, &results);
        }
        Ok((results, false))
    }
}

/// The functions that the build calls for `call`.
fn functions(call: &Evaluated) -> impl Iterator<Item = &str> {
    call.start.as_deref().into_iter().chain([&*call.function])
}

/// Takes out of `results` the texts of the pages, which are not of the program.
fn pages(results: &mut Results, calls: &[&Evaluated]) -> Vec<String> {
    let is_page = |module: &Module| {
        let gives = |call: &&&Evaluated| module.functions.iter().any(|function| function.name == call.function);
        calls.iter().find(gives).is_some_and(|call| call.start.is_some())
    };
    let (pages, others) = std::mem::take(&mut results.modules).into_iter().partition(is_page);
    results.modules = others;
    let pages: Vec<Module> = pages;
    pages.iter().filter_map(text).collect()
}

/// The first of `calls` that needs a variable without a value, with its name in its module. One that the program
/// assigns again has none for a closure of `comptime`, whose result would depend on what ran before. For a page it has
/// the value of its declaration, as in a server that starts.
fn unknown_of(program: &Program, calls: &[&Evaluated]) -> Option<Refused> {
    calls.iter().find_map(|call| {
        let Trimmed { mut unknown, mut changing, .. } = trim(program, &functions(call).collect::<Vec<_>>(), PREPARE);
        if call.start.is_none() {
            unknown.append(&mut changing);
        }
        let name = unknown.pop_first()?.rsplit('#').next().unwrap_or_default().to_owned();
        Some(Refused { node: call.node, why: Why::Unknown(name) })
    })
}

/// The functions that the runtime calls.
fn called(program: &Program) -> BTreeSet<String> {
    let initializers = match &program.initializers {
        Initializers::Each(names) => names.clone(),
        Initializers::Waiting(name) => vec![name.clone()],
    };
    initializers.into_iter().chain(program.handler.clone()).collect()
}
