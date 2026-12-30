//! `rt unpack` (061 `contracts/api-registry.md`): what the registry runs on each archive that somebody uploads.

use std::path::Path;
use std::{fs, io};

use rt_json_core::to_string;
use rt_pkg::archive::Files;
use rt_pkg::unpack::Unpacked;

use crate::args::Invocation;
use crate::commands::{Output, exit};

/// Checks an archive, prints what its manifest says and writes its files.
pub fn run(invocation: &Invocation) -> Output {
    done(invocation).unwrap_or_else(|output| output)
}

fn done(invocation: &Invocation) -> Result<Output, Output> {
    let Some(archive) = invocation.arguments.first() else {
        let message = "`rt unpack` needs the archive of a package".to_owned();
        let error = crate::args::UsageError { message, command: Some(invocation.command.name) };
        return Err(Output::usage(&error));
    };
    let bytes = fs::read(invocation.folder().join(archive));
    let bytes =
        bytes.map_err(|error| Output::error(&format!("cannot read `{archive}`: {error}"), exit::ENVIRONMENT))?;
    let refused = |why: String| Output::error(&format!("the package {why}"), exit::FAILURE);
    let found = Unpacked::of(&bytes).map_err(refused)?;
    if let Some(out) = invocation.value("--out") {
        let folder = invocation.folder().join(out);
        if folder.exists() {
            return Err(Output::error(&format!("`{out}` exists, and the files go in a new folder"), exit::FAILURE));
        }
        let failed = |error| Output::error(&format!("cannot write in `{out}`: {error}"), exit::ENVIRONMENT);
        write(&folder, &found.files).map_err(failed)?;
    }
    let text = to_string(&found.json());
    text.map(|text| Output::text(text + "\n")).map_err(|error| Output::error(&error.to_string(), exit::FAILURE))
}

/// Writes the files, whose paths lead to no other folder: `archive::check` has seen them.
pub(super) fn write(folder: &Path, files: &Files) -> io::Result<()> {
    for (path, bytes) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        fs::write(path, bytes)?;
    }
    Ok(())
}
