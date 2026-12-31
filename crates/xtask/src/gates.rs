//! The commands behind the gates: each gate is a list of steps, and a
//! [`Shell`] runs them, so tests can check the steps without starting processes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::check_deps::files;

/// Nightly toolchain used only by Miri and coverage.
pub const NIGHTLY: &str = "nightly-2026-08-26";

/// Variables of an outer build (such as the coverage build) that must not reach the steps of a gate.
pub const INHERITED_BUILD_ENV: &[&str] =
    &["RUSTFLAGS", "LLVM_PROFILE_FILE", "CARGO_TARGET_DIR", "RUSTC_WRAPPER", "RUSTUP_TOOLCHAIN", "CARGO_INCREMENTAL"];

/// Crates that Miri checks when they exist.
pub const MIRI_CRATES: &[&str] = &["rt-engine", "rt-gc", "rt-abi"];

/// One process to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Program name or path.
    pub program: String,
    /// Arguments.
    pub args: Vec<String>,
    /// Working directory.
    pub dir: PathBuf,
    /// Variables set for the process, on top of the inherited environment.
    pub env: Vec<(String, String)>,
}

impl Step {
    /// A step running `program` with `args` in `dir`.
    #[must_use]
    pub fn new(program: &str, args: &[&str], dir: &Path) -> Self {
        Step {
            program: program.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            dir: dir.to_owned(),
            env: Vec::new(),
        }
    }

    /// The step as a command line, its variables first, for messages.
    #[must_use]
    pub fn line(&self) -> String {
        let env = self.env.iter().map(|(name, value)| format!("{name}={value}"));
        env.chain(std::iter::once(self.program.clone())).chain(self.args.iter().cloned()).collect::<Vec<_>>().join(" ")
    }
}

/// Runs steps.
pub trait Shell {
    /// Runs `step`; `Ok(true)` when it exits with status 0.
    ///
    /// # Errors
    ///
    /// When the program cannot be started.
    fn run(&mut self, step: &Step) -> Result<bool, String>;
}

/// The shell of the machine: inherits standard output and error.
#[derive(Debug, Default)]
pub struct System;

/// The executable `program` names: a path with a `/`, taken from `dir` when relative, or the first executable file
/// of that name in the directories of `path`. Some emulators start a missing program as a child that exits with 127
/// instead of failing to start it, so the gate looks the program up itself.
fn locate(program: &str, dir: &Path, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt as _;
    let executable = |candidate: &Path| {
        std::fs::metadata(candidate).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        let candidate = dir.join(program);
        return executable(&candidate).then_some(candidate);
    }
    std::env::split_paths(path?).map(|entry| entry.join(program)).find(|candidate| executable(candidate))
}

impl Shell for System {
    fn run(&mut self, step: &Step) -> Result<bool, String> {
        let path = step.env.iter().find(|(name, _)| name == "PATH").map(|(_, value)| std::ffi::OsString::from(value));
        let path = path.or_else(|| std::env::var_os("PATH"));
        if locate(&step.program, &step.dir, path.as_deref()).is_none() {
            return Err(format!("cannot start `{}`: not found", step.program));
        }
        let mut command = std::process::Command::new(&step.program);
        for name in INHERITED_BUILD_ENV {
            command.env_remove(name);
        }
        command
            .args(&step.args)
            .envs(step.env.iter().map(|(name, value)| (name, value)))
            .current_dir(&step.dir)
            .status()
            .map(|status| {
                if !status.success() {
                    eprintln!("{}", failure_note(&step.line(), status));
                }
                status.success()
            })
            .map_err(|error| format!("cannot start `{}`: {error}", step.program))
    }
}

/// The line printed for a step that failed: its command and how it ended, an exit code or the signal that killed it,
/// so that a program that dies without printing anything still says why.
#[must_use]
pub fn failure_note(line: &str, status: std::process::ExitStatus) -> String {
    format!("`{line}` ended with {status}")
}

/// Runs `steps` in order and stops at the first failure.
///
/// # Errors
///
/// The command line of the step that failed or could not start.
pub fn run_all(shell: &mut dyn Shell, steps: &[Step]) -> Result<(), String> {
    for step in steps {
        if !shell.run(step)? {
            return Err(format!("`{}` failed", step.line()));
        }
    }
    Ok(())
}

/// The folders with programs of the repository.
const PROGRAMS: [&str; 3] = ["std", "registry", "examples"];

/// The folders whose programs have the format and no lint: some are wrong on purpose, and the templates are parts of
/// projects.
const FORMATTED: [&str; 2] = ["e2e/programs", "crates/rt-project/templates"];

/// A step that runs `rt`, built from this tree, on programs of `root`. Cargo looks for its configuration from the folder
/// it runs in, so a `root` outside this tree needs the path of ours: without it the build is incremental and has no
/// `sccache`.
fn rt(root: &Path, args: &[&str]) -> Step {
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/../rt-cli/Cargo.toml");
    let config = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.cargo/config.toml");
    let run = ["run", "--quiet", "--config", config, "--manifest-path", manifest, "--"];
    Step::new("cargo", &[&run, args].concat(), root)
}

/// The step that puts the library of this tree where the `rt` of [`rt`] looks for it: in the folder above that of the
/// program.
fn library() -> Step {
    let tree = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Step::new("ln", &["-sfn", "../std", "target/std"], &tree)
}

/// The files of a folder that `rt` formats or lints.
fn programs(root: &Path, dir: &str) -> std::io::Result<Vec<PathBuf>> {
    let mut found = files(&root.join(dir))?;
    found.retain(|file| file.extension().is_some_and(|extension| extension == "ts" || extension == "tsx"));
    Ok(found)
}

/// `cargo xtask fmt`: the Rust code, then the programs of the repository.
///
/// # Errors
///
/// The I/O error of listing the programs.
pub fn fmt(root: &Path) -> std::io::Result<Vec<Step>> {
    let mut steps = vec![Step::new("cargo", &["fmt", "--all", "--check"], root)];
    let mut dirs = Vec::new();
    for dir in PROGRAMS.into_iter().chain(FORMATTED) {
        if !programs(root, dir)?.is_empty() {
            dirs.push(dir);
        }
    }
    if !dirs.is_empty() {
        steps.push(rt(root, &[&["fmt", "--check"], dirs.as_slice()].concat()));
    }
    Ok(steps)
}

/// The projects of the programs of the repository. A program outside every project gives its folder of [`PROGRAMS`],
/// where `rt lint` fails for want of a manifest.
fn projects(root: &Path) -> std::io::Result<BTreeSet<PathBuf>> {
    let mut found = BTreeSet::new();
    for dir in PROGRAMS {
        for file in programs(root, dir)? {
            let own = file.ancestors().take_while(|folder| *folder != root).find(|dir| dir.join("rt.toml").is_file());
            found.insert(own.map_or_else(|| root.join(dir), Path::to_path_buf));
        }
    }
    Ok(found)
}

/// The shell scripts of the repository. Those among the fixtures of a test are its data.
fn scripts(root: &Path) -> std::io::Result<Vec<String>> {
    let found = files(root)?;
    let own = found.iter().map(|file| file.strip_prefix(root).unwrap_or(file));
    let own = own.filter(|file| file.extension().is_some_and(|extension| extension == "sh"));
    let own = own.filter(|file| !file.components().any(|part| part.as_os_str() == "fixtures"));
    Ok(own.map(|file| file.to_string_lossy().into_owned()).collect())
}

/// `cargo xtask lint`: Clippy with warnings as errors, `shellcheck` on every shell script, and
/// `rt lint` on every program of the repository.
///
/// # Errors
///
/// The I/O error of listing the scripts and the programs.
pub fn lint(root: &Path) -> std::io::Result<Vec<Step>> {
    let mut steps = vec![Step::new("cargo", &["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], root)];
    let scripts = scripts(root)?;
    if !scripts.is_empty() {
        let mut step = Step::new("shellcheck", &["-x"], root);
        step.args.extend(scripts);
        steps.push(step);
    }
    let projects = projects(root)?;
    if !projects.is_empty() {
        steps.push(library());
    }
    for project in projects {
        let folder = project.strip_prefix(root).unwrap_or(&project).to_string_lossy().into_owned();
        steps.push(rt(root, &["lint", "--deny-warnings", "-C", &folder]));
    }
    Ok(steps)
}

/// `cargo xtask programs`: every program of the system tests and every example compiles. It takes minutes, so its test is
/// not among those of the workspace, nor in what Clippy sees of them.
#[must_use]
pub fn compiled(root: &Path) -> Vec<Step> {
    let own = ["-p", "rt-cli", "--test", "programs"];
    vec![
        Step::new("cargo", &[&["clippy"], &own[..], &["--", "-D", "warnings"]].concat(), root),
        Step::new("cargo", &[&["test"], &own[..]].concat(), root),
    ]
}

/// The tests Miri runs in a crate of [`MIRI_CRATES`]. The unit tests always; of `rt-gc` and `rt-abi`, written for rt,
/// also the integration tests, except those that start processes or need assembly.
fn miri_targets(name: &str) -> &'static [&'static str] {
    match name {
        "rt-gc" => &["--lib", "--tests"],
        "rt-abi" => &["--lib", "--test", "layouts", "--test", "bigint", "--test", "entry_points"],
        _ => &["--lib"],
    }
}

/// `cargo xtask miri`: Miri on each crate of [`MIRI_CRATES`] that exists.
#[must_use]
pub fn miri(root: &Path) -> Vec<Step> {
    let toolchain = format!("+{NIGHTLY}");
    MIRI_CRATES
        .iter()
        .filter(|name| root.join("crates").join(name).join("Cargo.toml").is_file())
        .map(|name| {
            let args = [&[toolchain.as_str(), "miri", "test", "--package", name], miri_targets(name)].concat();
            Step::new("cargo", &args, root)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Shell, Step, System, run_all};
    use std::path::Path;

    struct Fake(Vec<bool>, Vec<String>);

    impl Shell for Fake {
        fn run(&mut self, step: &Step) -> Result<bool, String> {
            self.1.push(step.line());
            Ok(self.0.remove(0))
        }
    }

    #[test]
    fn a_failed_step_says_how_it_ended() {
        let exited = std::process::Command::new("sh").args(["-c", "exit 3"]).status().expect("sh runs");
        assert_eq!(super::failure_note("sh -c exit 3", exited), "`sh -c exit 3` ended with exit status: 3");
        let killed = std::process::Command::new("sh").args(["-c", "kill -9 $$"]).status().expect("sh runs");
        let note = super::failure_note("sh", killed);
        assert!(note.contains("signal: 9"), "{note}");
    }

    #[test]
    fn rt_is_built_with_the_configuration_of_this_tree() {
        let step = super::rt(Path::new("/elsewhere"), &["fmt"]);
        let config = step.args.iter().skip_while(|arg| *arg != "--config").nth(1).expect("a configuration");
        let text = std::fs::read_to_string(config).expect("the configuration");
        assert!(text.contains("incremental = false") && text.contains("sccache"), "{text}");
    }

    #[test]
    fn run_all_stops_at_the_first_failure() {
        let here = Path::new(".");
        let steps = [Step::new("a", &[], here), Step::new("b", &["x"], here), Step::new("c", &[], here)];
        let mut shell = Fake(vec![true, false, true], Vec::new());
        assert_eq!(run_all(&mut shell, &steps), Err("`b x` failed".to_owned()));
        assert_eq!(shell.1, ["a", "b x"]);
    }

    #[test]
    fn a_missing_program_is_reported() {
        let step = Step::new("rt-no-such-program", &[], Path::new("."));
        assert!(System.run(&step).expect_err("missing").contains("rt-no-such-program"));
    }

    #[test]
    fn a_program_is_found_on_the_path_or_by_its_path() {
        let path = std::ffi::OsString::from("/no/such/dir:/bin:/usr/bin");
        assert!(super::locate("sh", Path::new("."), Some(&path)).is_some());
        assert!(super::locate("rt-no-such-program", Path::new("."), Some(&path)).is_none());
        assert!(super::locate("sh", Path::new("."), None).is_none());
        assert_eq!(super::locate("sh", Path::new("/bin"), None), None, "a bare name is never taken from the folder");
        assert!(super::locate("./sh", Path::new("/bin"), None).is_some());
        assert!(super::locate("./rt-no-such-program", Path::new("/bin"), None).is_none());
        assert!(super::locate("/etc/hosts", Path::new("."), None).is_none(), "not executable");
    }
}
