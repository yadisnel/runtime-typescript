//! The calls of `comptime` in `rt build`: the packages that have them with what each one declares, their limits, and
//! what stops the build at its place.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use rt_names::MANIFEST_FILE;
use rt_project::analysis::Analysis;
use rt_project::disk;
use rt_project::manifest::Manifest;
use rt_project::project::Project;
use rt_project::proto_types::described;
use rt_project::schema;
use rtc_analysis::model::Node;
use rtc_cache::Store;
use rtc_comptime::build::{Build, Package, Ran, Refused, Why};
use rtc_comptime::worker::Reason;
use rtc_comptime::world::Denied;
use rtc_diag::source_map::LineIndex;
use rtc_diag::{Code, Diagnostic, Span};
use rtc_driver::{Lowered, Stage};
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::Root;

use crate::build::{Failure, Settings, locales, source_date};
use crate::record;
use crate::sandbox::{Limits, evaluate};

/// `comptime.memory` when the project does not say.
const MEMORY: u64 = 2 << 30;
/// `comptime.timeout` when the project does not say.
const TIME: Duration = Duration::from_secs(30);

/// Runs the calls of the program and puts their results in it. What they read is asked of `files` too, which the record
/// of the build remembers.
///
/// # Errors
///
/// The first call without a result.
pub fn resolve(
    lowered: &mut Lowered,
    (project, analysis): (&Project, &Analysis),
    settings: &Settings,
    files: &dyn SourceProvider,
) -> Result<Vec<Ran>, Failure> {
    if lowered.evaluated.is_empty() {
        return Ok(Vec::new());
    }
    let start = Instant::now();
    let packages = packages(project, analysis, files)?;
    let limits = limits(&project.manifest);
    let store = Store::new(settings.cache.clone());
    let locales = locales(project, lowered)?;
    let build = Build {
        packages: &packages,
        store: Some(&store),
        toolchain: &record::version(),
        heap: limits.heap(),
        time: time()?,
        locales: &locales,
        run: &|request| evaluate(request, limits),
        schema: &|call, text| described(&analysis.checked.program, call, text),
    };
    let ran = build.resolve(&mut lowered.program, &lowered.evaluated);
    let ran = ran.map_err(|refused| Failure::Found(vec![diagnostic(&refused, analysis)]))?;
    for (place, is_folder) in ran.iter().flat_map(|ran| ran.reads.iter().map(|r| (ran.root.join(&r.path), r.is_folder)))
    {
        let Some(place) = disk::text(&place) else { continue };
        if is_folder {
            files.entries(&place);
        } else {
            files.read(&place);
        }
    }
    lowered.timings.stages.push((Stage::Comptime, start.elapsed()));
    Ok(ran)
}

/// Whether `failure` is that this machine cannot confine the calls, none of which has run.
#[must_use]
pub fn is_unconfined(failure: &Failure) -> bool {
    let Failure::Found(found) = failure else { return false };
    found.iter().any(|one| one.code == Code::ComptimeSandboxUnavailable.name())
}

/// `SOURCE_DATE_EPOCH` in milliseconds.
fn time() -> Result<Option<i64>, Failure> {
    Ok(source_date()?.and_then(|seconds| i64::try_from(seconds).ok()?.checked_mul(1000)))
}

fn limits(manifest: &Manifest) -> Limits {
    let time = schema::duration(manifest.text("comptime.timeout")).map_or(TIME, Duration::from_micros);
    Limits { memory: schema::size(manifest.text("comptime.memory")).unwrap_or(MEMORY), time }
}

/// The packages of the program, in the order in which their modules initialize. The modules that the compiler writes,
/// as the router with its tables, go with the library: nothing that they call reads a file.
fn packages(project: &Project, analysis: &Analysis, files: &dyn SourceProvider) -> Result<Vec<Package>, Failure> {
    let context = project.context()?;
    let modules = &analysis.graph.modules;
    let mut roots: Vec<&Root> = Vec::new();
    for root in analysis.graph.order.iter().map(|id| &modules[*id].root) {
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    let package = |root: &Root| {
        let of_root = |(_, id): &(usize, &usize)| modules[**id].root == *root;
        let own = analysis.typed.iter().enumerate().filter(of_root).map(|(file, _)| file);
        let written = analysis.checked.program.modules.iter().map(|module| module.file);
        let written = written.filter(|file| *root == Root::Std && is_written(*file, analysis));
        let of: BTreeSet<usize> = own.chain(written).collect();
        let (root, patterns) = match root {
            Root::Project => (project.folder.clone(), read(&project.manifest)),
            Root::Std => (context.toolchain.clone().into(), Vec::new()),
            Root::Dependency(name) => {
                let folder = context.dependencies.get(name).map(|found| found.folder.clone()).unwrap_or_default();
                let path = format!("{folder}/{MANIFEST_FILE}");
                let text = files.read(&path).unwrap_or_default();
                let found = Project::of(Path::new(&path), &String::from_utf8_lossy(&text))?;
                (folder.into(), read(&found.manifest))
            }
        };
        Ok(Package { root, patterns, files: of })
    };
    roots.into_iter().map(package).collect()
}

/// Whether the compiler writes the module at `file`, which has no source of its own.
fn is_written(file: usize, analysis: &Analysis) -> bool {
    file >= analysis.typed.len()
}

fn read(manifest: &Manifest) -> Vec<String> {
    manifest.texts("comptime.read").into_iter().map(str::to_owned).collect()
}

/// What stops the build, at the call or at the file of content that its data comes from.
fn diagnostic(refused: &Refused, analysis: &Analysis) -> Diagnostic {
    let found = at_call(refused, analysis);
    let moved = analysis.content.moved(found.clone());
    let Why::Failed(Reason::Threw(stack)) = &refused.why else { return moved };
    if moved.primary == found.primary {
        return moved;
    }
    // The data of a collection is not of its type: each line of the error is a problem of a file.
    let problems = stack.split("\n    at ").next().unwrap_or(stack);
    let mut problems = problems.strip_prefix("TypeError: ").unwrap_or(problems).lines();
    let first =
        Diagnostic { primary: moved.primary, ..Code::ContentFrontmatter.diagnostic(problems.next().unwrap_or("")) };
    problems.fold(first, Diagnostic::note)
}

fn at_call(refused: &Refused, analysis: &Analysis) -> Diagnostic {
    let (code, message, note) = match &refused.why {
        Why::Unknown(name) => (Code::ComptimeCapture, format!("the build does not know the value of `{name}`"), None),
        Why::Failed(reason) => failed(reason),
        Why::Schema(what) => (Code::EncodingProto, what.clone(), None),
    };
    let found = code.diagnostic(message);
    let found = if is_written(refused.node.file, analysis) {
        found
    } else {
        let (start, end) = place_of(refused.node, analysis);
        found.at(Span { file: analysis.typed[refused.node.file], start, end }, "")
    };
    match note {
        Some(note) => found.note(note),
        None => found,
    }
}

/// The code of `reason`, its message and what else there is to say.
fn failed(reason: &Reason) -> (Code, String, Option<String>) {
    let only = |code, message: &str| (code, message.to_owned(), None);
    match reason {
        Reason::Threw(stack) => {
            let (first, frames) = stack.split_once('\n').unwrap_or((stack, ""));
            let frames = (!frames.is_empty()).then(|| frames.to_owned());
            (Code::ComptimeThrew, format!("the function threw `{first}`"), frames)
        }
        Reason::Unfit(what) => {
            (Code::ComptimeNotSerializable, format!("the result has {what}, which cannot be written"), None)
        }
        Reason::Memory => only(Code::ComptimeMemory, "the function needs more memory than `comptime.memory` gives"),
        Reason::TimedOut(limit) => {
            (Code::ComptimeTimeout, format!("the function did not end in {} s", limit.as_secs_f64()), None)
        }
        Reason::Unconfined(lack) => {
            let message = "this machine cannot confine the code that `comptime` runs";
            (Code::ComptimeSandboxUnavailable, message.to_owned(), Some(lack.clone()))
        }
        Reason::Denied(Denied::Read(path)) => {
            (Code::ComptimeDeniedRead, format!("`[comptime] read` does not declare `{path}`"), None)
        }
        Reason::Denied(Denied::Write) => only(Code::ComptimeDeniedWrite, "the function changes a file"),
        Reason::Denied(Denied::Network) => only(Code::ComptimeDeniedNetwork, "the function uses the network"),
        Reason::Denied(Denied::Process) => only(Code::ComptimeDeniedProcess, "the function starts a process"),
        Reason::Denied(Denied::Clock) => {
            only(Code::ComptimeDeniedClock, "the function reads the clock, and the build has no date")
        }
        Reason::Denied(Denied::Varying(what)) => {
            let message = format!("the function asks for {what}, which changes from one build to another");
            (Code::ComptimeNotReproducible, message, None)
        }
        Reason::Codegen(error) => {
            (Code::BuildUnsupported, format!("the build cannot compile the function: {error}"), None)
        }
        Reason::Broken(how) => {
            (Code::ComptimeThrew, "the process of the function ended without a result".to_owned(), Some(how.clone()))
        }
    }
}

/// The lines of `--explain-comptime`: each call that the project or a package has, where its result came from and what
/// its package read.
#[must_use]
pub fn explained(ran: &[Ran], analysis: &Analysis) -> String {
    let mut out = String::new();
    for package in ran {
        let from = if package.is_cached { "cache" } else { "evaluated" };
        for call in package.calls.iter().filter(|call| !is_written(call.file, analysis)) {
            // Writing to a string cannot fail.
            let _ = writeln!(out, "{}  {from}", place(*call, analysis));
        }
        for read in &package.reads {
            let what = if read.is_folder { "folder" } else { "file" };
            let _ = writeln!(out, "  {what} {}{}", read.path, if read.hash.is_none() { " (not there)" } else { "" });
        }
    }
    out
}

/// The bytes of a call in its file as it was written. The parser counts from 1.
fn place_of(call: Node, analysis: &Analysis) -> (u32, u32) {
    let written = |offset: u32| analysis.checked.program.written_at(call.file, offset);
    (written(call.lo.saturating_sub(1)), written(call.hi.saturating_sub(2)) + 1)
}

fn place(call: Node, analysis: &Analysis) -> String {
    let source = &analysis.sources[analysis.typed[call.file]];
    let at = LineIndex::new(&source.text).position(place_of(call, analysis).0);
    format!("{}:{}:{}", source.path, at.line, at.column)
}
