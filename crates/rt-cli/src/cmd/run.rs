//! `rt run`: a script compiled once and run with its arguments.

use std::ffi::OsStr;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use rt_names::MANIFEST_FILE;
use rt_project::analysis::analyse_script;
use rt_project::assets::Making;
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError};
use rt_project::schema::is_name;
use rt_project::trace::Traced;
use rtc_cache::Store;
use rtc_codegen_common::backend::BuildMode;
use rtc_diag::Report;

use crate::args::{Invocation, UsageError};
use crate::assets::KeptImages;
use crate::build::{Failure, Settings, build, lower};
use crate::cmd::build::{settings, with_crates};
use crate::cmd::check::{in_folder, printed, without_project};
use crate::cmd::clean::user_cache;
use crate::cmd::session::ready;
use crate::commands::{Output, exit};
use crate::comptime;
use crate::config_file;
use crate::record::Records;

/// The folder of the executables of scripts, in the cache that their modules use.
const EXECUTABLES: &str = "run";
/// The folder of the scripts without a project, in the cache of the user.
const SCRIPTS: &str = "scripts";
/// The name of a script whose file cannot name a package.
const UNNAMED: &str = "script";
/// The extensions of the files that are programs.
const EXTENSIONS: [&str; 3] = ["ts", "tsx", "mts"];

/// Compiles the script when it has changed, and leaves the process to it.
pub fn run(invocation: &Invocation) -> Output {
    let made = script(invocation).and_then(|script| made(invocation, &script));
    let (executable, warnings, project) = match made {
        Ok(made) => made,
        Err(output) => return output,
    };
    // What follows is of the program, so what rt has to say goes first. A reader that is gone reads neither.
    let _ = warnings.print();
    let mut command = Command::new(&executable);
    command.args(&invocation.rest).current_dir(invocation.folder());
    config_file::tell(&mut command, &project, config_file::given().as_deref());
    let error = command.exec();
    Output::error(&format!("cannot run `{}`: {error}", executable.display()), exit::ENVIRONMENT)
}

/// The path of the script, after links.
fn script(invocation: &Invocation) -> Result<PathBuf, Output> {
    let wrong = |message: String| Output::usage(&UsageError { message, command: Some(invocation.command.name) });
    let given = invocation.arguments.first().ok_or_else(|| wrong("`rt run` needs the path of a script".to_owned()))?;
    let path = in_folder(invocation, given);
    let is_program = path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| EXTENSIONS.contains(&ext));
    // `a.d.ts` only declares.
    let has_code = path.file_stem().is_some_and(|stem| Path::new(stem).extension() != Some(OsStr::new("d")));
    if !is_program || !has_code {
        return Err(wrong(format!("`{given}` is not a TypeScript program")));
    }
    path.canonicalize().map_err(|error| wrong(format!("cannot read `{given}`: {error}")))
}

/// The executable of the script, what the compiler warns of it and the folder of its project.
fn made(invocation: &Invocation, script: &Path) -> Result<(PathBuf, Output, PathBuf), Output> {
    let (project, cache) = project_of(invocation, script)?;
    let id = rt_blake3::hash(script.as_os_str().as_encoded_bytes());
    // Half of the hash tells the scripts of a cache apart.
    let id = id.first_chunk().map_or(0, |half| u128::from_be_bytes(*half));
    let out = cache.join(EXECUTABLES).join(format!("{id:032x}"));
    let settings = Settings { out, cache, cdn: None, ..settings(invocation, &project) };
    let (executable, warnings) = executable_of(invocation, &project, script, settings)?;
    Ok((executable, warnings, project.folder))
}

/// The executable of `script`, a file of `project`, compiled when something has changed since the last time.
pub(super) fn executable_of(
    invocation: &Invocation,
    project: &Project,
    script: &Path,
    settings: Settings,
) -> Result<(PathBuf, Output), Output> {
    let missing = |error: ProjectError| without_project(invocation, error);
    let settings = with_crates(invocation, project, settings).map_err(missing)?;
    let records = Records::new(project, &settings).map_err(missing)?;
    if let Some((executable, _)) = records.unchanged() {
        return Ok((executable, Output::default()));
    }
    deep(|| compiled(invocation, project, script, &settings, &records))
}

/// The project that the script is in, with the folder of its cache.
fn project_of(invocation: &Invocation, script: &Path) -> Result<(Project, PathBuf), Output> {
    let folder = script.parent().unwrap_or(script);
    let given = invocation.value("--manifest-path").map(|path| in_folder(invocation, path));
    let manifest = given.or_else(|| folder.ancestors().map(|dir| dir.join(MANIFEST_FILE)).find(|path| path.is_file()));
    let missing = |error: ProjectError| without_project(invocation, error);
    if let Some(manifest) = manifest {
        let found = Project::find(folder, manifest.to_str()).and_then(|project| ready(invocation, project));
        let project = found.map_err(missing)?;
        let cache = project.root().join(crate::cmd::clean::PROJECT_CACHE);
        return Ok((project, cache));
    }
    let Some(cache) = user_cache() else {
        return Err(Output::error("neither `XDG_CACHE_HOME` nor `HOME` is set", exit::ENVIRONMENT));
    };
    let name = script.file_stem().and_then(|name| name.to_str()).filter(|name| is_name(name)).unwrap_or(UNNAMED);
    let text = format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\n");
    let project = Project::of(&folder.join(MANIFEST_FILE), &text).map_err(missing)?;
    Ok((project, cache.join(SCRIPTS)))
}

fn compiled(
    invocation: &Invocation,
    project: &Project,
    script: &Path,
    settings: &Settings,
    records: &Records,
) -> Result<(PathBuf, Output), Output> {
    let outside = || {
        let message = format!("`{}` is not in the project `{}`", script.display(), project.folder.display());
        Output::error(&message, exit::USAGE)
    };
    let path = script.strip_prefix(&project.folder).ok().and_then(Path::to_str).ok_or_else(outside)?;
    let files = Traced::new(&Disk, &records.written);
    let threads = Threads::of(invocation.value("--jobs"));
    let store = Store::new(settings.cache.clone());
    let kept = KeptImages(&store);
    let is_release = settings.code.mode == BuildMode::Release;
    let making = Making::Files { kept: &kept, cdn: None, is_static: false, is_release };
    let analysis = analyse_script(project, path.to_owned(), (threads, making), &files);
    let mut analysis = analysis.map_err(|error| without_project(invocation, error))?;
    let report = Report::new(std::mem::take(&mut analysis.found));
    let mut output = printed(invocation, &report, &analysis.sources);
    if report.fails(project.manifest.on("build.deny_warnings")) {
        output.code = exit::FAILURE;
        return Err(output);
    }
    analysis.checked = analysis.checked.link();
    let done = lower(&analysis, settings).and_then(|mut lowered| {
        comptime::resolve(&mut lowered, (project, &analysis), settings, &files)?;
        build(project, lowered, &analysis.assets, settings)
    });
    let done = done.map_err(|failure| match failure {
        Failure::Other(message) => Output::error(&message, exit::FAILURE),
        Failure::Found(found) => {
            Output { code: exit::FAILURE, ..printed(invocation, &Report::new(found), &analysis.sources) }
        }
    })?;
    if report.diagnostics.is_empty() && done.warnings.is_empty() {
        records.keep(&files.finish(), &done.files);
    }
    output.err.extend(done.warnings.iter().map(|warning| format!("warning: {warning}\n")));
    Ok((done.executable, output))
}
