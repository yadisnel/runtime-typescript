//! The islands of a project: what is wrong with them, and the modules of the browser that a build serves.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use rtc_assets::manifest::address;
use rtc_assets::output::{Output, hashed};
use rtc_client::islands::{Island, follow, found, has_links, keep_maps, mark, place};
use rtc_client::props::{NotSerializable, check};
use rtc_client::{Client, Functions, Live, NoStubs, Problem, Settings, Wanted, misplaced, said_module, write};
use rtc_diag::Code;
use rtc_resolve::graph::Graph;
use rtc_resolve::hosted::function_name;
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::{Context, Root, TargetKind, root_folder};
use rtc_resolve::worker::Worker;
use rtc_types::Checked;
use rtc_types::intern::Interner;
use rtc_types::ir::{Callable, Program, ServerFunction};

use crate::assets::Making;
use crate::beacons::Beacons;
use crate::early;
use crate::hot::{self, Islands, Place};
use crate::messages::{Extracted, TextFile, extracted};
use crate::project::Project;
use crate::source_maps::{self, Written};
use crate::text_names::Misfit;
use crate::worker::SiteWorker;

/// What the end of the address of a module says before the name of its island.
const SEPARATOR: &str = "#";
/// The file of `std/` with the language of what no page asks for.
const USUAL: &str = "ui/client/usual.ts";
/// What the name of the file with the texts of the base locale has in the place of a language.
const BASE: &str = "texts";
/// The module that serves the functions in the program of the tests.
const HOSTED: &str = "rt:test/hosted.ts";

/// Gives each call of `island` in the modules of `graph` the argument with the place of its code.
pub(crate) fn prepare(graph: &mut Graph) {
    for module in
        graph.modules.iter_mut().filter(|module| module.root != Root::Std && module.kind == TargetKind::Source)
    {
        if let Some(program) = &mut module.program {
            mark(program);
        }
    }
}

/// The code of the browser and what is wrong with it.
#[derive(Default)]
pub(crate) struct Browser {
    pub outputs: Vec<Output>,
    pub misfits: Vec<Misfit>,
    /// What `rt dev` changes in the pages; nothing in another build.
    pub islands: Islands,
}

/// Writes the modules of the islands of `checked`, and in their calls where each one is. A program with type errors has
/// none. `own` are the files of the project, `ids` has the place in the graph of each one of the program, and `written`
/// gives any of them.
pub(crate) fn browser<'a>(
    checked: &mut Checked,
    (own, ids, written): (&[usize], &[usize], &dyn Fn(usize) -> Written<'a>),
    (context, files, graph): (&Context, &dyn SourceProvider, &Graph),
    making: Making<'_>,
    project: &Project,
) -> Browser {
    if !checked.diagnostics.is_empty() {
        return Browser::default();
    }
    let mut types = checked.program.types.clone();
    let islands = found(&checked.program, &mut types);
    let has_links = has_links(&checked.program);
    if islands.is_empty() && !has_links {
        return Browser { misfits: outside(checked, own, &Live::default()), ..Browser::default() };
    }
    let mut misfits: Vec<Misfit> = islands.iter().filter_map(|island| wrong(checked, &mut types, island)).collect();
    let base_path = project.manifest.text("routing.base_path");
    let beacons = Beacons::of(&project.manifest);
    let library = |path: &str| {
        let made = beacons.module(path).or_else(|| usual(path, project));
        made.or_else(|| of_library(path, (context, files)))
    };
    let (is_release, base) = form(making, base_path);
    let served = |name: &str, bytes: &[u8]| hashed(&format!("{name}.js"), bytes);
    let callable = callable(&checked.program);
    let stubs = Functions { all: &callable.all, forms: &callable.forms, base: base_path };
    let first = beacons.files();
    let messages = extracted(&checked.program);
    let settings = Settings {
        is_release,
        is_hot: matches!(making, Making::Whole { .. }),
        library: &library,
        messages: &messages.ids,
        stubs: &stubs,
        has_links,
        first: &first,
        served: &served,
    };
    let exported: Vec<(&Island, Wanted)> =
        islands.iter().filter_map(|island| Some((island, wanted(island)?))).collect();
    let all: Vec<Wanted> = exported.iter().map(|(_, wanted)| wanted.clone()).collect();
    let client = write(&checked.program, &all, &settings);
    misfits.extend(client.problems.iter().map(misfit));
    // The code of an island that is wrong is of no island yet.
    if misfits.is_empty() {
        misfits = outside(checked, own, &client.live);
    }
    if matches!(making, Making::Types) || !misfits.is_empty() {
        return Browser { misfits, ..Browser::default() };
    }
    let files = settings.is_hot.then(|| hot::files(checked, &client.live, (graph, ids), context));
    let place = |files| of_dev(checked, &mut types, &exported, (&client, &messages, (base, is_release)), files);
    let islands = files.map(place).unwrap_or_default();
    tell_server(&mut checked.program, &client, (has_links, base), written);
    let exported = exported.iter().map(|(island, _)| *island);
    let outputs = outputs(checked, (exported, ids), (client, &messages), (base, is_release));
    Browser { outputs, misfits, islands }
}

/// What `rt dev` changes of the islands `exported`, whose code is all of `files`.
fn of_dev(
    checked: &Checked,
    types: &mut Interner,
    exported: &[(&Island, Wanted)],
    (client, messages, form): (&Client, &Extracted, (&str, bool)),
    files: BTreeSet<PathBuf>,
) -> Islands {
    let runtime = client.runtime.and_then(|at| address_of(client, at, form.0)).unwrap_or_default();
    let mut places = BTreeMap::new();
    for (((island, wanted), at), reached) in exported.iter().zip(&client.wanted).zip(&client.reached) {
        let Some((module, name)) = at else { continue };
        let Some(address) = address_of(client, *module, form.0) else { continue };
        let Some(of) = checked.program.module(island.file).map(|module| module.name.clone()) else { continue };
        let files = messages.files(reached).unwrap_or_default();
        let texts = files.iter().map(|file| texts_of(file, &of, form, &mut Vec::new()));
        let given = [hot::props(checked, types, island)].into_iter().chain(texts).collect::<Vec<_>>().join(SEPARATOR);
        let address = [address, name.clone()].join(SEPARATOR);
        places.insert((of, wanted.export.clone()), Place { address, given });
    }
    Islands { runtime, places, files }
}

/// The module with the usual language of the site, if `path` is that one.
fn usual(path: &str, project: &Project) -> Option<String> {
    (path == USUAL).then(|| format!("export const usual = {:?};\n", project.manifest.text("i18n.default")))
}

/// The text of the file `path` of `std/`.
fn of_library(path: &str, (context, files): (&Context, &dyn SourceProvider)) -> Option<String> {
    let folder = root_folder(context, &Root::Std).ok()?;
    String::from_utf8(files.read(&format!("{folder}/{path}"))?).ok()
}

/// Whether the files are those of the release mode, and what their addresses start with.
fn form<'m>(making: Making<'m>, base_path: &'m str) -> (bool, &'m str) {
    match making {
        Making::Files { cdn, is_release, .. } => (is_release, cdn.unwrap_or(base_path)),
        Making::Types | Making::Whole { .. } => (false, base_path),
    }
}

/// The service worker with the rules `rules`; none for a command that makes no file.
pub(crate) fn worker(
    rules: Worker,
    program: &Program,
    library: (&Context, &dyn SourceProvider),
    making: Making<'_>,
    project: &Project,
) -> Option<SiteWorker> {
    if matches!(making, Making::Types) {
        return None;
    }
    let pages = project.manifest.text("routing.base_path");
    let (is_release, files) = form(making, pages);
    let settings = Settings {
        is_release,
        is_hot: false,
        library: &|path| of_library(path, library),
        messages: &HashMap::new(),
        stubs: &NoStubs,
        has_links: false,
        first: &[],
        served: &|name, _| name.to_owned(),
    };
    let code = rtc_client::worker(program, &settings);
    Some(SiteWorker { rules, code, files: files.to_owned(), pages: pages.to_owned() })
}

/// The server functions that the islands may call, by the names that they have in their URLs.
fn callable(program: &Program) -> Callable {
    if program.modules.iter().all(|module| module.name != HOSTED) {
        return program.callable.clone();
    }
    // The module of the application of the tests is written before there are types, which the usual names have.
    let named = |function: &ServerFunction| {
        let path = program.module(function.file).map_or("", |module| module.name.as_str());
        ServerFunction { name: function_name(path, &function.export), ..function.clone() }
    };
    let Callable { all, forms } = &program.callable;
    Callable { all: all.iter().map(named).collect(), forms: forms.clone() }
}

/// Writes in the code of the server where the runtime of `client` is, when the pages have links, and the source maps of
/// the modules.
fn tell_server<'a>(
    program: &mut Program,
    client: &Client,
    (has_links, base): (bool, &str),
    written: &dyn Fn(usize) -> Written<'a>,
) {
    if let Some(runtime) = client.runtime.filter(|_| has_links).and_then(|at| client.modules.get(at)) {
        follow(program, &address(&runtime.name, base));
    }
    keep_maps(program, |program| {
        source_maps::text(&client.modules, written, &|file, offset| program.written_at(file, offset))
    });
}

/// The modules of `client`, once the call of each of the `islands` says where its own is, and the pages, by the place in
/// the graph that `ids` has of each file, those that load with them.
fn outputs<'i>(
    checked: &mut Checked,
    (islands, ids): (impl Iterator<Item = &'i Island>, &[usize]),
    (client, messages): (Client, &Extracted),
    (base, is_release): (&str, bool),
) -> Vec<Output> {
    let mut texts: Vec<Output> = Vec::new();
    let mut with_page: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for ((island, at), reached) in islands.zip(&client.wanted).zip(&client.reached) {
        if let Some(text) = at.as_ref().and_then(|at| place_of(&client, at, base)) {
            let name = checked.program.module(island.file).map_or("", |module| module.name.as_str());
            let files = messages.files(reached).unwrap_or_default();
            let files = files.iter().map(|file| texts_of(file, name, (base, is_release), &mut texts));
            let text = [text].into_iter().chain(files).collect::<Vec<_>>().join(SEPARATOR);
            place(&mut checked.program, island.file, island.span, &text);
        }
        let module =
            at.as_ref().filter(|_| island.loads_with_page).and_then(|(module, _)| address_of(&client, *module, base));
        if let Some((module, id)) = module.zip(ids.get(island.file)) {
            let known = with_page.entry(*id).or_default();
            if !known.contains(&module) {
                known.push(module);
            }
        }
    }
    if let Some(runtime) = client.runtime.and_then(|at| address_of(&client, at, base)) {
        early::fill(&mut checked.program, &runtime, &with_page);
    }
    let modules = client.modules.into_iter().map(|module| Output::named(module.name, module.text.into_bytes()));
    modules.chain(texts).collect()
}

/// What the call of an island of `module` says of the file with its texts in a language: the language, which the base
/// locale does not say, and its address, which is empty without texts. The file goes to `outputs`.
fn texts_of(file: &TextFile, module: &str, (base, is_release): (&str, bool), outputs: &mut Vec<Output>) -> String {
    let place = if file.said.is_empty() {
        String::new()
    } else {
        let stem = module.rsplit('/').next().and_then(|name| name.split('.').next()).unwrap_or_default();
        let language = if file.locale.is_empty() { BASE } else { &file.locale };
        let made = Output::new(&format!("{stem}.{language}.js"), said_module(&file.said, is_release).into_bytes());
        let place = address(&made.name, base);
        // Two islands may use the same texts.
        if outputs.iter().all(|output| output.name != made.name) {
            outputs.push(made);
        }
        place
    };
    if file.locale.is_empty() { place } else { [file.locale.as_str(), &place].join(SEPARATOR) }
}

fn misfit(problem: &Problem) -> Misfit {
    let code = Code::from_name(problem.code).unwrap_or(Code::UiNotInBrowser);
    Misfit { message: problem.message.clone(), ..Misfit::at(code, problem.file, problem.span) }
}

/// What the files `own` do only in the browser where no island has it.
fn outside(checked: &Checked, own: &[usize], live: &Live) -> Vec<Misfit> {
    misplaced(&checked.program, own.iter().copied(), live).iter().map(misfit).collect()
}

fn wanted(island: &Island) -> Option<Wanted> {
    Some(Wanted { file: island.file, export: island.export.clone()?, props: island.props })
}

/// The module of the runtime, the one of an island and its name there.
fn place_of(client: &Client, (module, name): &(usize, String), base: &str) -> Option<String> {
    let of = |module: usize| address_of(client, module, base);
    Some([of(client.runtime?)?, of(*module)?, name.clone()].join(SEPARATOR))
}

/// Where the module `at` of `client` is served.
fn address_of(client: &Client, at: usize, base: &str) -> Option<String> {
    Some(address(&client.modules.get(at)?.name, base))
}

/// Why the browser cannot have `island`.
fn wrong(checked: &Checked, types: &mut Interner, island: &Island) -> Option<Misfit> {
    let at = |code, message| Some(Misfit { message, ..Misfit::at(code, island.file, island.span) });
    if island.export.is_none() {
        let message = "the browser asks for an island by the name of its export, and this one has none";
        return at(Code::UiNotInBrowser, message.to_owned());
    }
    let NotSerializable { path, ty } = check(&checked.program, types, island.props?).err()?;
    let shown = types.display(ty);
    at(Code::UiIslandProps, format!("the prop `{path}` has the type `{shown}`, which cannot travel to the browser"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codes_of_the_emitter_are_in_the_catalogue() {
        assert_eq!(Code::from_name(rtc_client::NOT_IN_BROWSER), Some(Code::UiNotInBrowser));
        assert_eq!(Code::from_name(rtc_client::CLIENT_ONLY), Some(Code::UiClientOnly));
        assert!(Code::from_name(rtc_client::DYNAMIC_IMPORT).is_some());
        assert_eq!(Code::from_name(rtc_client::SERVER_IN_CLIENT), Some(Code::ModuleServerInClient));
    }
}
