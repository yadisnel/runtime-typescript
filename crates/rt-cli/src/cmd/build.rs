//! `rt build`: the executable of a project (040 FR-008).

use std::fmt::Write as _;
use std::num::NonZeroUsize;
use std::path::Path;
use std::time::Instant;

use rt_names::{LINUX_ARM64, LINUX_X64, Target};
use rt_project::analysis::{Analysis, analyse};
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError};
use rt_project::trace::Traced;
use rt_project::tsconfig;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{BuildMode, CodegenOptions};
use rtc_diag::Report;
use rtc_link::dist::DebugInfo;
use rtc_link::inputs::Libc;

use crate::args::Invocation;
use crate::build::{Done, Emit, Failure, Settings, build, emit, lower, machine, table};
use crate::cmd::check::{printed, without_project};
use crate::cmd::clean::{PROJECT_CACHE, size, user_cache};
use crate::cmd::members::{Member, members};
use crate::cmd::session::network;
use crate::commands::{Output, exit};
use crate::crates::{Native, native};
use crate::record::Records;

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

/// Builds one project.
fn built(invocation: &Invocation, project: &Project) -> Output {
    let start = Instant::now();
    let settings = match with_crates(invocation, project, settings(invocation, project)) {
        Ok(settings) => settings,
        Err(error) => return without_project(invocation, error),
    };
    let records = match Records::new(project, &settings) {
        Ok(records) => records,
        Err(error) => return without_project(invocation, error),
    };
    let is_whole = !["--emit", "--explain"].into_iter().any(|option| invocation.value(option).is_some());
    let is_right = tsconfig::drift(&project.folder, 0).is_none_or(|(found, _)| found.is_empty());
    if let Some((executable, size)) = records.unchanged().filter(|_| is_whole && is_right) {
        return up_to_date(invocation, &shown(&executable, project), size);
    }
    deep(|| {
        let files = Traced::new(&Disk, &records.written);
        let analysis = match analyse(project, &[], Threads::of(invocation.value("--jobs")), &files) {
            Ok(analysis) => analysis,
            Err(error) => return without_project(invocation, error),
        };
        let trace = files.finish();
        let keep = |done: &Done| records.keep(&trace, &done.files);
        checked(invocation, project, analysis, &Asked { settings: &settings, start, keep: &keep })
    })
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
    let mut code = CodegenOptions::new(machine(target), BuildMode::Development);
    code.workers = NonZeroUsize::new(Threads::of(invocation.value("--jobs")).0).unwrap_or(NonZeroUsize::MIN);
    if !cpu.is_empty() {
        cpu.clone_into(&mut code.cpu);
    }
    let out = invocation.value("--out").map_or(project.folder.join("dist"), |out| invocation.folder().join(out));
    let debug = DebugInfo::of(invocation.has("--strip"), invocation.has("--split-debuginfo"));
    let cache = project.root().join(PROJECT_CACHE);
    Settings { target, libc, debug, out, cache, user_cache: user_cache(), code, native: Native::default() }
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
    /// Records what the build made.
    keep: &'a dyn Fn(&Done),
}

/// Builds a project whose modules are read.
fn checked(invocation: &Invocation, project: &Project, mut analysis: Analysis, asked: &Asked<'_>) -> Output {
    let settings = asked.settings;
    let report = Report::new(std::mem::take(&mut analysis.found));
    // The next build would have to say the same again.
    let is_silent = report.diagnostics.is_empty();
    let mut output = printed(invocation, &report, &analysis.sources);
    if report.fails(project.manifest.on("build.deny_warnings")) {
        output.code = exit::FAILURE;
        return output;
    }
    analysis.checked = analysis.checked.link();
    if let Some(place) = invocation.value("--explain") {
        return after(&output, explain(place, &analysis));
    }
    let form = invocation.value("--emit").and_then(Emit::from_name);
    let made = lower(&analysis, settings).and_then(|lowered| match form {
        Some(form) => emit(form, &project.folder, &lowered, settings).map(|paths| {
            let paths = paths.iter().map(|path| format!("{}\n", shown(path, project)));
            Output::text(paths.collect())
        }),
        None => build(project, lowered, settings).map(|done| {
            if is_silent && done.warnings.is_empty() {
                (asked.keep)(&done);
            }
            told(invocation, project, &done, (settings, asked.start))
        }),
    });
    let made = match made {
        Ok(made) => made,
        Err(Failure::Other(message)) => Output::error(&message, exit::FAILURE),
        Err(Failure::Found(found)) => {
            Output { code: exit::FAILURE, ..printed(invocation, &Report::new(found), &analysis.sources) }
        }
    };
    after(&output, made)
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
fn explain(place: &str, analysis: &Analysis) -> Output {
    let (file, line) = match place.rsplit_once(':').map(|(file, line)| (file, line.parse())) {
        Some((file, Ok(line))) => (file, Some(line)),
        _ => (place, None),
    };
    let names = analysis.names();
    let Some(index) = names.iter().position(|name| name == file) else {
        return Output::error(&format!("`{file}` is no module of the program"), exit::USAGE);
    };
    let facts = rtc_analysis::analyze(&analysis.checked.program, &rtc_analysis::Options::default(), &Here);
    let text = &analysis.sources[analysis.typed[index]].text;
    Output::text(rtc_analysis::explain::explain(&facts, index, file, text, line))
}

/// `last` after what the analysis said, with its code.
fn after(said: &Output, mut last: Output) -> Output {
    last.out.insert_str(0, &said.out);
    last.err.insert_str(0, &said.err);
    last
}
