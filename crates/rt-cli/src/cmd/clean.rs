//! `rt clean`: the caches (018 FR-006).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::args::Invocation;
use crate::cmd::check::without_project;
use crate::commands::{Output, exit};
use crate::project::Project;

/// The cache of a project, in its folder.
pub(crate) const PROJECT_CACHE: &str = ".rt/cache";

/// Removes the cache of the project, or that of the user.
pub fn run(invocation: &Invocation) -> Output {
    let (path, shown) = if invocation.has("--global") {
        match user_cache() {
            Some(path) => (path.clone(), path.display().to_string()),
            None => return Output::error("neither `XDG_CACHE_HOME` nor `HOME` is set", exit::ENVIRONMENT),
        }
    } else {
        match Project::find(invocation) {
            Ok(project) => (project.folder.join(PROJECT_CACHE), PROJECT_CACHE.to_owned()),
            Err(error) => return without_project(invocation, error),
        }
    };
    let message = match remove(&path) {
        Ok(None) => "nothing to remove\n".to_owned(),
        Ok(Some(bytes)) => format!("removed `{shown}`: {}\n", size(bytes)),
        Err(error) => return Output::error(&format!("cannot remove `{shown}`: {error}"), exit::ENVIRONMENT),
    };
    if invocation.has("--quiet") { Output::default() } else { Output::note(message) }
}

/// The cache that every project of the user shares: `rt` in `XDG_CACHE_HOME`, or in `~/.cache`.
pub(crate) fn user_cache() -> Option<PathBuf> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let base = folder("XDG_CACHE_HOME").or_else(|| Some(folder("HOME")?.join(".cache")))?;
    Some(base.join("rt"))
}

/// Removes a folder and says how many bytes its files had; nothing when it does not exist. A link is removed, and what
/// it points to stays.
fn remove(path: &Path) -> io::Result<Option<u64>> {
    let found = match path.symlink_metadata() {
        Ok(found) => found,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !found.is_dir() {
        fs::remove_file(path)?;
        return Ok(Some(0));
    }
    let bytes = bytes_in(path);
    fs::remove_dir_all(path)?;
    Ok(Some(bytes))
}

/// The bytes of the files of a folder.
pub(crate) fn bytes_in(folder: &Path) -> u64 {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
        .map(|(path, found)| if found.is_dir() { bytes_in(&path) } else { found.len() })
        .sum()
}

/// A number of bytes for a person.
pub(crate) fn size(bytes: u64) -> String {
    let units = ["KiB", "MiB", "GiB"];
    if bytes < 1024 {
        return format!("{bytes} {}", if bytes == 1 { "byte" } else { "bytes" });
    }
    // Tenths of the unit, so that no float is needed.
    let mut tenths = bytes.saturating_mul(10) / 1024;
    let mut unit = 0;
    while tenths >= 10 * 1024 && unit + 1 < units.len() {
        tenths /= 1024;
        unit += 1;
    }
    format!("{}.{} {}", tenths / 10, tenths % 10, units[unit])
}

#[cfg(test)]
mod tests {
    use super::size;

    #[test]
    fn sizes_have_the_unit_that_fits() {
        let shown = [0, 1, 1023, 1024, 1536, 1024 * 1024 - 1, 5 << 20, 3 << 30, 5 << 40].map(size);
        let expected =
            ["0 bytes", "1 byte", "1023 bytes", "1.0 KiB", "1.5 KiB", "1023.9 KiB", "5.0 MiB", "3.0 GiB", "5120.0 GiB"];
        assert_eq!(shown, expected);
    }
}
