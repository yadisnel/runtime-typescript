//! The settings file of a program that `rt` starts (039 FR-002). An executable looks for it in its own folder, and those of
//! `rt run` and `rt dev` are in the cache.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

/// The file of the settings, beside the manifest.
const FILE: &str = "rt.config.toml";
/// The variable that names another one.
const VARIABLE: &str = "RT_CONFIG";

/// Tells the program of `command` where the settings file of the project in `folder` is, unless there is none or `given`,
/// the variable of this process, names one.
pub fn tell(command: &mut Command, folder: &Path, given: Option<&OsStr>) {
    let file = folder.join(FILE);
    if given.is_none() && file.is_file() {
        command.env(VARIABLE, file);
    }
}

/// The file that the variable of this process names.
#[must_use]
pub fn given() -> Option<OsString> {
    std::env::var_os(VARIABLE)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn told(folder: &Path, given: Option<&str>) -> Option<OsString> {
        let mut command = Command::new("program");
        tell(&mut command, folder, given.map(OsStr::new));
        command.get_envs().find(|(name, _)| *name == VARIABLE).and_then(|(_, value)| value.map(OsString::from))
    }

    #[test]
    fn the_program_knows_the_file_of_its_project() {
        let folder = std::env::temp_dir().join(format!("rt-config-file-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        assert_eq!(told(&folder, None), None);
        let file = folder.join(FILE);
        fs::write(&file, "").expect("a file");
        assert_eq!(told(&folder, None), Some(file.into_os_string()));
        assert_eq!(told(&folder, Some("other.toml")), None);
        fs::remove_dir_all(&folder).expect("the folder goes away");
    }
}
