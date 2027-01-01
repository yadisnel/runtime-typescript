//! The JavaScript of the islands of a program, written from its typed tree.

#![forbid(unsafe_code)]

mod blocks;
mod client_only;
mod emit;
mod enums;
mod facts;
mod hmr;
pub mod islands;
mod jsx;
mod link;
mod members;
mod names;
mod numbers;
mod parens;
mod print;
mod privates;
pub mod props;
mod rename;
mod said;
mod served;
mod stubs;
mod tree;
mod unit;
mod web_globals;
mod wire;

use std::collections::HashMap;

use rtc_swc::common::Span;
use rtc_types::intern::TypeId;
use rtc_types::ir::Program;

pub use client_only::{CLIENT_ONLY, DYNAMIC_IMPORT};
pub use emit::{NOT_IN_BROWSER, Problem};
pub use hmr::shape;
pub use link::Live;
pub use said::{Said, module as said_module};
pub use stubs::{Functions, NoStubs, SERVER_IN_CLIENT, Stub, Stubs};

use link::{Linked, Linker};
use served::{Names, Written};
use unit::{Key, Loader, RUNTIME};

/// What runs on each page with an island.
const START: &str = "start.ts";
/// What runs on the pages of a program with links or actions, whether they have islands or not.
const PAGES: &str = "pages.ts";
/// The code of the service worker of a site.
const WORKER: &str = "sw.ts";
/// The name of the module with the runtime.
const RUNTIME_NAME: &str = "rt";

/// Something that the browser loads by its name: an island.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// The file of the program that exports it.
    pub file: usize,
    /// The name of the export.
    pub export: String,
    /// The type of the props of an island, which the browser reads from the page.
    pub props: Option<TypeId>,
}

/// How the modules are made.
pub struct Settings<'a> {
    /// Whether the build is of the release mode: its integers wrap, and its variables have short names.
    pub is_release: bool,
    /// Whether `rt dev` may change the code of the islands while their pages are open.
    pub is_hot: bool,
    /// The text of a file of `std/`, by its path there.
    pub library: &'a dyn Fn(&str) -> Option<String>,
    /// The name of the messages of `rt:i18n` that a call makes, by its file and its place: their texts come beside the
    /// islands.
    pub messages: &'a HashMap<(usize, Span), String>,
    /// What the imports of the modules that run only on the server are.
    pub stubs: &'a dyn Stubs,
    /// Whether the runtime has the client router: the program has links or actions.
    pub has_links: bool,
    /// The files of `std/ui/client/` that each page runs before its islands start.
    pub first: &'a [&'a str],
    /// The name that the file `<name>.js` with these bytes is served by.
    pub served: &'a dyn Fn(&str, &[u8]) -> String,
}

/// Where the code of a module comes from, from a place of its text to the next one that says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mapping {
    /// The line of the text, from 0.
    pub line: u32,
    /// The column, from 0, in UTF-16 code units.
    pub column: u32,
    /// The file of the program.
    pub file: usize,
    /// The place of the code there, in bytes.
    pub offset: u32,
}

/// A module of the browser.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Code {
    /// The name that it is served by.
    pub name: String,
    /// Its text.
    pub text: String,
    /// The names of the modules that it imports, without those that it loads with `import()`.
    pub imports: Vec<String>,
    /// Where its code comes from, in the order of its text; nothing for the runtime.
    pub mappings: Vec<Mapping>,
}

/// The JavaScript of a program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Client {
    /// The modules, each after the ones that it imports.
    pub modules: Vec<Code>,
    /// The module of each thing wanted, by its index, and its name there; none when its file exports nothing with that
    /// name.
    pub wanted: Vec<Option<(usize, String)>>,
    /// The declarations of the program that each thing wanted needs, by their file and their place.
    pub reached: Vec<Vec<(usize, Span)>>,
    /// The index of the module that each page with an island or a link runs.
    pub runtime: Option<usize>,
    /// What the browser cannot run.
    pub problems: Vec<Problem>,
    /// What the browser gets of the program.
    pub live: Live,
}

/// Writes what the browser needs for `wanted`, which are exports of `program` before [`rtc_types::Checked::link`].
#[must_use]
pub fn write(program: &Program, wanted: &[Wanted], settings: &Settings<'_>) -> Client {
    let runtime = |path: &str| (settings.library)(path).and_then(|text| print::parse(&text));
    let start = if settings.has_links { PAGES } else { START };
    let mut linker = Linker::new(Loader::new(program, settings), &runtime);
    let run = settings.first.iter().chain([&start]).map(|file| Key::Runtime(format!("{RUNTIME}{file}")));
    let whole = if settings.is_hot { hmr::whole().to_vec() } else { Vec::new() };
    let found = linker.link(wanted, &run.collect::<Vec<_>>(), &whole);
    let problems = std::mem::take(&mut linker.loader.problems);
    let live = linker.live();
    let reached = found.found.iter().map(|one| linker.reach(*one)).collect();
    Client { reached, problems, live, ..written(program, found, settings) }
}

/// The script of the service worker of a site, which the browser runs apart from its pages. It reads what it keeps from
/// `rtSite`, a constant that goes before it.
#[must_use]
pub fn worker(program: &Program, settings: &Settings<'_>) -> String {
    let runtime = |path: &str| (settings.library)(path).and_then(|text| print::parse(&text));
    let mut linker = Linker::new(Loader::new(program, settings), &runtime);
    let found = linker.link(&[], &[Key::Runtime(format!("{RUNTIME}{WORKER}"))], &[]);
    written(program, found, settings).modules.pop().map(|module| module.text).unwrap_or_default()
}

/// The uses, in the files `files` of `program`, of what only the browser runs where no island has them.
/// `live` is what the browser gets.
#[must_use]
pub fn misplaced(program: &Program, files: impl Iterator<Item = usize>, live: &Live) -> Vec<Problem> {
    files.flat_map(|file| client_only::misplaced(program, file, live)).collect()
}

fn written(program: &Program, linked: Linked, settings: &Settings<'_>) -> Client {
    let runtime = linked.chunks.iter().position(|chunk| chunk.file.is_none());
    let exports: Vec<_> = linked.chunks.iter().map(|chunk| chunk.exports.clone()).collect();
    let own = linked.chunks.iter().map(|chunk| {
        let path = chunk.file.and_then(|file| program.module(file)).map(|module| module.name.clone());
        (path.as_deref().map_or_else(|| RUNTIME_NAME.to_owned(), short_name), path.unwrap_or_default())
    });
    let names = Names::new(own, settings.served);
    let written = linked.chunks.into_iter().map(|chunk| {
        let (imports, loads) = (chunk.imports.keys().copied().collect(), chunk.loads.iter().copied().collect());
        let (text, mappings) = print::chunk(chunk, names.marks(), &exports, settings.is_release);
        Written { text, mappings, imports, loads }
    });
    Client { modules: names.give(&written.collect::<Vec<_>>()), wanted: linked.wanted, runtime, ..Client::default() }
}

/// The name of the file `path` without its folders and its extension.
fn short_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.split('.').next().unwrap_or(file).to_owned()
}
