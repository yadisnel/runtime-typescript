//! `rt build`: the executable of a project (040 FR-008).

use std::fmt::Write as _;
use std::num::NonZeroUsize;
use std::path::Path;
use std::time::Instant;

use rt_names::{LINUX_ARM64, LINUX_X64, Target};
use rt_project::analysis::{Analysis, analyse};
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::Project;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{BuildMode, CodegenOptions};
use rtc_diag::Report;
use rtc_link::dist::DebugInfo;
use rtc_link::inputs::Libc;

use crate::args::Invocation;
use crate::build::{Emit, Failure, Settings, build, emit, lower, machine, table};
use crate::cmd::check::{printed, without_project};
use crate::cmd::clean::size;
use crate::cmd::project;
use crate::commands::{Output, exit};

/// Builds the project, or writes or explains what the compiler makes of it.
pub fn run(invocation: &Invocation) -> Output {
    let start = Instant::now();
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    let settings = settings(invocation, &project);
    deep(|| {
        let analysis = match analyse(&project, &[], Threads::of(invocation.value("--jobs")), &Disk) {
            Ok(analysis) => analysis,
            Err(error) => return without_project(invocation, error),
        };
        checked(invocation, &project, analysis, &settings, start)
    })
}

/// The target of this machine.
const HOST: Target = if cfg!(target_arch = "x86_64") { LINUX_X64 } else { LINUX_ARM64 };

fn settings(invocation: &Invocation, project: &Project) -> Settings {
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
    Settings { target, libc, debug, out, code }
}

/// Builds a project whose modules are read.
fn checked(
    invocation: &Invocation,
    project: &Project,
    mut analysis: Analysis,
    settings: &Settings,
    start: Instant,
) -> Output {
    let report = Report::new(std::mem::take(&mut analysis.found));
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
        None => executable(invocation, project, lowered, settings, start),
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

fn executable(
    invocation: &Invocation,
    project: &Project,
    lowered: rtc_driver::Lowered,
    settings: &Settings,
    start: Instant,
) -> Result<Output, Failure> {
    let done = build(project, lowered, settings)?;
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
    Ok(Output::note(err))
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
