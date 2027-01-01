//! `rt build`: the executable of a project.

use std::fmt::Write as _;
use std::fs;
use std::num::NonZeroUsize;
use std::path::Path;
use std::time::Instant;

use rt_names::{LINUX_ARM64, LINUX_X64, Target};
use rt_project::analysis::{Analysis, analyse, analyse_with};
use rt_project::assets::Making;
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep, free};
use rt_project::project::{Project, ProjectError};
use rt_project::trace::Traced;
use rt_project::tsconfig;
use rtc_analysis::parallel::Here;
use rtc_cache::Store;
use rtc_codegen_common::backend::{BuildMode, CodegenOptions};
use rtc_codegen_llvm::LlvmBackend;
use rtc_comptime::build::Ran;
use rtc_diag::Report;
use rtc_driver::Lowered;
use rtc_link::dist::DebugInfo;
use rtc_link::inputs::Libc;

use crate::analyze::{History, REPORT};
use crate::args::Invocation;
use crate::assets::{KeptImages, Placing};
use crate::build::{Done, Emit, Failure, Settings, build_with, emit, lower_with, machine, table};
use crate::cmd::build_static::{self, Written};
use crate::cmd::check::{printed, without_project};
use crate::cmd::clean::{PROJECT_CACHE, size, user_cache};
use crate::cmd::members::{Member, members};
use crate::cmd::session::network;
use crate::commands::{Output, exit};
use crate::comptime;
use crate::crates::{Native, native};
use crate::record::Records;
use crate::release;
use crate::stills;

/// Builds the project, or writes or explains what the compiler makes of it. Of several members of a workspace, those
/// that make no program are only checked.
pub fn run(invocation: &Invocation) -> Output {
    let members = match members(invocation) {
        Ok(members) => members,
        Err(error) => return without_project(invocation, error),
    };
    let mut output = Output::default();
    for member in &members {
        let is_built = member.path.is_none() || member.project.is_program();
        let one = if is_built { built(invocation, &member.project) } else { only_checked(invocation, member) };
        output = after(&output, one);
        if output.code != exit::SUCCESS {
            break;
        }
    }
    output
}

/// Checks a member that is only imported.
fn only_checked(invocation: &Invocation, member: &Member) -> Output {
    let threads = Threads::of(invocation.value("--jobs"));
    let analysis = match deep(|| analyse(&member.project, &[], threads, &Disk)) {
        Ok(analysis) => analysis,
        Err(error) => return without_project(invocation, error),
    };
    let report = Report::new(analysis.found);
    let mut output = printed(invocation, &report, &analysis.sources);
    if report.fails(member.project.manifest.on("build.deny_warnings")) {
        output.code = exit::FAILURE;
    } else if !invocation.has("--quiet") {
        let name = member.project.manifest.text("package.name");
        let _ = writeln!(output.err, "checked `{name}`, which makes no program");
    }
    output
}

/// The files of the assets of a build with `settings`; `is_static` for a site without a program.
fn files_of<'k>(settings: &'k Settings, kept: &'k KeptImages<'_>, is_static: bool) -> Making<'k> {
    let is_release = settings.code.mode == BuildMode::Release;
    Making::Files { kept, cdn: settings.cdn.as_deref(), is_static, is_release }
}

/// Builds one project.
fn built(invocation: &Invocation, project: &Project) -> Output {
    let start = Instant::now();
    let settings = match release::asked(invocation, settings(invocation, project)) {
        Ok(settings) => settings,
        Err(output) => return output,
    };
    if let Some(cdn) = settings.cdn.as_ref().filter(|cdn| !is_address(cdn)) {
        let message = format!("`{cdn}` is not the address of a CDN: write it whole, as in `https://cdn.example.com`");
        return Output::error(&message, exit::USAGE);
    }
    let settings = match with_crates(invocation, project, settings) {
        Ok(settings) => settings,
        Err(error) => return without_project(invocation, error),
    };
    let records = match Records::new(project, &settings) {
        Ok(records) => records,
        Err(error) => return without_project(invocation, error),
    };
    let is_whole = !["--emit", "--explain"].into_iter().any(|option| invocation.value(option).is_some())
        && !invocation.has(EXPLAINED);
    let is_static = invocation.has(build_static::OPTION);
    let is_program = is_whole && !is_static;
    let is_right = tsconfig::drift(&project.folder, 0).is_none_or(|(found, _)| found.is_empty());
    if let Some((executable, size)) = records.unchanged().filter(|_| is_program && is_right) {
        return analyzed(invocation, project, &settings, up_to_date(invocation, &shown(&executable, project), size));
    }
    let output = deep(|| {
        let files = Traced::new(&Disk, &records.written);
        let store = Store::new(settings.cache.clone());
        let kept = KeptImages(&store);
        let making = if is_whole { files_of(&settings, &kept, is_static) } else { Making::Types };
        let making = (Threads::of(invocation.value("--jobs")), making);
        let analysis = match analyse_with(project, &[], making, &files) {
            Ok(analysis) => analysis,
            Err(error) => return without_project(invocation, error),
        };
        let asked = Asked { settings: &settings, start, files: &files };
        let (output, done) = checked(invocation, project, analysis, &asked);
        if let Some(done) = done {
            records.keep(&files.finish(), &done.files);
        }
        output
    });
    if is_program { analyzed(invocation, project, &settings, output) } else { output }
}

/// Writes the report of `--analyze` for the executable that `output` tells.
fn analyzed(invocation: &Invocation, project: &Project, settings: &Settings, mut output: Output) -> Output {
    if output.code != exit::SUCCESS || !invocation.has("--analyze") {
        return output;
    }
    let folder = Store::new(settings.cache.clone()).link_folder(settings.target.name, settings.code.mode.name());
    let path = settings.out.join(REPORT);
    let page = History::new(&folder).page(project.manifest.text("package.name"));
    match page.and_then(|page| fs::write(&path, page)) {
        Ok(()) if invocation.has("--quiet") => {}
        Ok(()) => {
            let _ = writeln!(output.err, "its sizes are in `{}`", shown(&path, project));
        }
        Err(error) => {
            let _ = writeln!(output.err, "error: cannot write `{}`: {error}", shown(&path, project));
            output.code = exit::FAILURE;
        }
    }
    output
}

/// The option that says what the calls of `comptime` did.
const EXPLAINED: &str = "--explain-comptime";

/// Whether the assets can have `cdn` before their paths, in a page and in a style sheet.
fn is_address(cdn: &str) -> bool {
    let host = cdn.strip_prefix("https://").or_else(|| cdn.strip_prefix("http://"));
    let is_part = |c: char| c.is_ascii_alphanumeric() || "-._~:/[]%".contains(c);
    host.is_some_and(|host| host.starts_with(|c: char| c != '/') && host.chars().all(is_part))
}

fn up_to_date(invocation: &Invocation, path: &str, bytes: u64) -> Output {
    if invocation.has("--quiet") {
        return Output::default();
    }
    Output::note(format!("`{path}` is up to date: {}\n", size(bytes)))
}

/// The target of this machine.
const HOST: Target = if cfg!(target_arch = "x86_64") { LINUX_X64 } else { LINUX_ARM64 };

/// The settings that the command line and the manifest give.
pub(super) fn settings(invocation: &Invocation, project: &Project) -> Settings {
    // The names that no target has are usage errors, found when the arguments are read.
    let target = invocation.value("--target").and_then(Target::from_name).unwrap_or(HOST);
    let libc = if invocation.value("--libc") == Some("gnu") { Libc::Gnu } else { Libc::Musl };
    let cpu = invocation.value("--cpu").unwrap_or_else(|| project.manifest.text("build.cpu"));
    let is_release = invocation.has("--release")
        || invocation.value("--emit").and_then(Emit::from_name).is_some_and(Emit::is_release);
    let mode = if is_release { BuildMode::Release } else { BuildMode::Development };
    let mut code = CodegenOptions::new(machine(target), mode);
    code.workers = NonZeroUsize::new(Threads::of(invocation.value("--jobs")).0).unwrap_or(NonZeroUsize::MIN);
    if !cpu.is_empty() {
        cpu.clone_into(&mut code.cpu);
    }
    let out = invocation.value("--out").map_or(project.folder.join("dist"), |out| invocation.folder().join(out));
    let debug = DebugInfo::of(invocation.has("--strip"), invocation.has("--split-debuginfo"));
    let cache = project.root().join(PROJECT_CACHE);
    let cdn = invocation.value("--cdn").unwrap_or_else(|| project.manifest.text("build.assets.cdn"));
    let cdn = (!cdn.is_empty()).then(|| cdn.to_owned());
    Settings {
        target,
        libc,
        debug,
        out,
        cache,
        user_cache: user_cache(),
        kept: invocation.value("--keep").map(str::to_owned),
        is_offline: invocation.offline(),
        cdn,
        placing: Placing::Manifest,
        code,
        llvm: LlvmBackend::default(),
        native: Native::default(),
        runtime: "",
        is_verbose: invocation.has("--verbose"),
        places: None,
    }
}

/// The settings with the crates of the project, built for its target.
pub(super) fn with_crates(
    invocation: &Invocation,
    project: &Project,
    settings: Settings,
) -> Result<Settings, ProjectError> {
    let native = native(project, network(invocation), settings.target, settings.libc)?;
    Ok(Settings { native, ..settings })
}

/// A build that is under way.
struct Asked<'a> {
    settings: &'a Settings,
    /// When the command began.
    start: Instant,
    /// The files, which remember what the build asks.
    files: &'a Traced<'a>,
}

/// Builds a project whose modules are read. It gives what was built when another build would have nothing to do or to say.
fn checked(
    invocation: &Invocation,
    project: &Project,
    mut analysis: Analysis,
    asked: &Asked<'_>,
) -> (Output, Option<Done>) {
    let report = Report::new(std::mem::take(&mut analysis.found));
    // The next build would have to say the same again.
    let is_silent = report.diagnostics.is_empty();
    let mut output = printed(invocation, &report, &analysis.sources);
    if report.fails(project.manifest.on("build.deny_warnings")) {
        output.code = exit::FAILURE;
        return (output, None);
    }
    analysis.checked = analysis.checked.link();
    if let Some(place) = invocation.value("--explain") {
        return (after(&output, explain(place, &analysis, asked.settings.code.mode)), None);
    }
    let mut kept = None;
    let made = made(invocation, project, &analysis, asked).map(|(output, done)| {
        kept = done.filter(|done| is_silent && done.warnings.is_empty());
        output
    });
    let made = match made {
        Ok(made) => made,
        Err(Failure::Other(message)) => Output::error(&message, exit::FAILURE),
        Err(Failure::Found(found)) => {
            Output { code: exit::FAILURE, ..printed(invocation, &Report::new(found), &analysis.sources) }
        }
    };
    // To free the types and the trees takes a tenth of a second in a large program, which nobody has to wait for.
    free(analysis);
    (after(&output, made), kept)
}

/// What `--emit` says when the modules that it writes have the calls of `comptime` and not their results.
const WITH_CALLS: &str = "warning: this machine cannot confine the code that `comptime` runs, so the modules have its calls \
    in the place of their results\n";

/// Writes the modules of a program in the form that `--emit` asks for. It runs nothing that `ran` has not, and builds
/// nothing, so a machine that cannot confine the calls of `comptime` writes them too.
fn emitted(
    form: Emit,
    project: &Project,
    (lowered, ran): (&Lowered, Result<Vec<Ran>, Failure>),
    settings: &Settings,
) -> Result<Output, Failure> {
    let err = match ran {
        Ok(_) => "",
        Err(failure) if comptime::is_unconfined(&failure) => WITH_CALLS,
        Err(failure) => return Err(failure),
    };
    let paths = emit(form, &project.folder, lowered, settings)?;
    let paths = paths.iter().map(|path| format!("{}\n", shown(path, project)));
    Ok(Output { out: paths.collect(), err: err.to_owned(), ..Output::default() })
}

/// What the command line asks for of a program without errors, with what was built.
fn made(
    invocation: &Invocation,
    project: &Project,
    analysis: &Analysis,
    asked: &Asked<'_>,
) -> Result<(Output, Option<Done>), Failure> {
    let settings = asked.settings;
    let is_static = invocation.has(build_static::OPTION);
    if is_static {
        build_static::check(analysis)?;
    }
    let mut lowered = lower_with(analysis, settings, &stills::routes(analysis))?;
    let ran = comptime::resolve(&mut lowered, (project, analysis), settings, asked.files);
    let form = invocation.value("--emit").and_then(Emit::from_name);
    if let Some(form) = form.filter(|_| !invocation.has(EXPLAINED)) {
        return Ok((emitted(form, project, (&lowered, ran), settings)?, None));
    }
    let ran = ran?;
    if invocation.has(EXPLAINED) {
        return Ok((Output::text(comptime::explained(&ran, analysis)), None));
    }
    if is_static {
        let written = build_static::write(invocation, (project, analysis), &ran, settings)?;
        return Ok((exported(invocation, project, &written), None));
    }
    let pages = stills::section(stills::made(analysis, ran.iter().flat_map(|ran| &ran.pages))?)?;
    let done = build_with(project, lowered, (&analysis.assets, &pages), settings)?;
    Ok((told(invocation, project, &done, (settings, asked.start)), Some(done)))
}

/// What the person reads of a site that was written.
fn exported(invocation: &Invocation, project: &Project, written: &Written) -> Output {
    if invocation.has("--quiet") {
        return Output::default();
    }
    let Written { folder, pages, assets } = written;
    Output::note(format!("wrote the site in `{}`: pages {pages}, assets {assets}\n", shown(folder, project)))
}

/// What the person reads of a build.
fn told(invocation: &Invocation, project: &Project, done: &Done, (settings, start): (&Settings, Instant)) -> Output {
    let mut err = String::new();
    // Writing to a string cannot fail.
    for warning in &done.warnings {
        let _ = writeln!(err, "warning: {warning}");
    }
    if invocation.has("--timings") {
        err.push_str(&table(&done.timings));
    }
    if let Some(command) = &done.command {
        let _ = writeln!(err, "{command}");
    }
    if !invocation.has("--quiet") {
        let path = shown(&done.executable, project);
        let seconds = start.elapsed().as_secs_f64();
        let (target, bytes) = (settings.target.name, size(done.size));
        let _ = writeln!(err, "built `{path}` for {target}: {bytes} in {seconds:.2} s");
    }
    Output::note(err)
}

/// A path as the person knows it: from the folder of the project when it is inside.
fn shown(path: &Path, project: &Project) -> String {
    path.strip_prefix(&project.folder).unwrap_or(path).display().to_string()
}

/// The decisions of the compiler at `<file>` or `<file>:<line>`.
fn explain(place: &str, analysis: &Analysis, mode: BuildMode) -> Output {
    let (file, line) = match place.rsplit_once(':').map(|(file, line)| (file, line.parse())) {
        Some((file, Ok(line))) => (file, Some(line)),
        _ => (place, None),
    };
    let names = analysis.names();
    let Some(index) = names.iter().position(|name| name == file) else {
        return Output::error(&format!("`{file}` is no module of the program"), exit::USAGE);
    };
    let options = rtc_analysis::Options { debugger: mode == BuildMode::Development, ..Default::default() };
    let facts = rtc_analysis::analyze(&analysis.checked.program, &options, &Here);
    let text = &analysis.sources[analysis.typed[index]].text;
    Output::text(rtc_analysis::explain::explain(&facts, index, file, text, line))
}

/// `last` after what the analysis said, with its code.
fn after(said: &Output, mut last: Output) -> Output {
    last.out.insert_str(0, &said.out);
    last.err.insert_str(0, &said.err);
    last
}
