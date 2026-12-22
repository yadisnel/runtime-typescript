//! `rt debug`: a debugger on an executable of rt, with the printers of its values and the sources of the project (017
//! FR-008).

use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

use rt_project::project::{Project, toolchain};

use crate::args::{Invocation, UsageError};
use crate::commands::{Output, exit};

/// The folder of the toolchain with the scripts of the debuggers.
const SCRIPTS: &str = "debug";

/// Becomes the debugger, so that the terminal and its signals are the debugger's.
pub fn run(invocation: &Invocation) -> Output {
    let Some(app) = invocation.arguments.first() else {
        let message = "`rt debug` needs an executable, such as `dist/app`".to_owned();
        return Output::usage(&UsageError { message, command: Some("debug") });
    };
    let app = match invocation.folder().join(app).canonicalize() {
        Ok(app) => app,
        Err(error) => return Output::error(&format!("cannot debug `{app}`: {error}"), exit::ENVIRONMENT),
    };
    // Without a project the sources are looked for from the current folder.
    let sources = Project::path(invocation.folder(), invocation.value("--manifest-path"))
        .ok()
        .and_then(|path| Some(path.parent()?.to_path_buf()));
    let sources = sources.or_else(|| invocation.folder().canonicalize().ok()).unwrap_or_default();
    let lldb = invocation.has("--lldb");
    let (debugger, script) = if lldb { ("lldb", "rt_lldb.py") } else { ("gdb", "rt_gdb.py") };
    let script = toolchain().join(SCRIPTS).join(script);
    if !script.is_file() {
        return Output::error(&format!("the toolchain lacks `{}`", script.display()), exit::ENVIRONMENT);
    }
    let arguments = if lldb { lldb_arguments } else { gdb_arguments }(&script, &sources);
    let error = Command::new(debugger).args(arguments).arg(app).args(&invocation.rest).exec();
    let message = if error.kind() == ErrorKind::NotFound {
        format!("`{debugger}` is not installed or is not in PATH")
    } else {
        format!("cannot run `{debugger}`: {error}")
    };
    Output::error(&message, exit::ENVIRONMENT)
}

/// The arguments before the program and its own ones. The paths of the debugging information are relative to the project.
fn gdb_arguments(script: &Path, sources: &Path) -> Vec<OsString> {
    let words = ["-q".into(), "-iex".into(), joined("directory ", sources), "-iex".into(), joined("source ", script)];
    words.into_iter().chain(["--args".into()]).collect()
}

fn lldb_arguments(script: &Path, sources: &Path) -> Vec<OsString> {
    let import = quoted("command script import ", script);
    let map = quoted("settings set target.source-map . ", sources);
    vec!["-O".into(), import, "-O".into(), map, "--".into()]
}

/// A command of `gdb` that takes the rest of its line as a path.
fn joined(command: &str, path: &Path) -> OsString {
    let mut line = OsString::from(command);
    line.push(path);
    line
}

/// A command of `lldb`, which takes words apart as a shell does.
fn quoted(command: &str, path: &Path) -> OsString {
    let path = path.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
    format!("{command}\"{path}\"").into()
}
