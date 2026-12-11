//! `cargo xtask test` (001 FR-009): builds every test executable with `cargo test --no-run`, then runs each one in its
//! crate's folder. A test program with its own `main` that a script drives (a server the script queries) is run
//! through that script, declared in the crate's `Cargo.toml`:
//!
//! ```toml
//! [package.metadata.rt.test-drivers]
//! metrics_tester = ["python3", "tests/data/prometheus_test.py", "--exporter", "{bin}"]
//! ```
//!
//! Drivers apply on Linux, the only platform (D-002). Elsewhere a driven program is empty, like every
//! Linux-only test, and runs by itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::gates::{INHERITED_BUILD_ENV, Shell, Step};
use crate::json::{self, Value};
use crate::{ctx, manifest};

/// A test executable from cargo's build messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Executable {
    /// Folder of the crate's `Cargo.toml`.
    pub dir: PathBuf,
    /// Name of the test target.
    pub name: String,
    /// Path of the built executable.
    pub path: PathBuf,
}

/// The test executables named in `cargo test --no-run --message-format=json` output.
#[must_use]
pub fn executables(cargo_json: &str) -> Vec<Executable> {
    let mut out = Vec::new();
    for message in cargo_json.lines().filter_map(|line| json::parse(line).ok()) {
        let is_test = message.get("profile").and_then(|p| p.get("test")) == Some(&Value::Bool(true));
        let path = message.get("executable").and_then(Value::as_str);
        let manifest = message.get("manifest_path").and_then(Value::as_str);
        let name = message.get("target").and_then(|t| t.get("name")).and_then(Value::as_str);
        if let (true, Some(path), Some(manifest), Some(name)) = (is_test, path, manifest, name) {
            let dir = Path::new(manifest).parent().unwrap_or(Path::new(".")).to_path_buf();
            out.push(Executable { dir, name: name.to_owned(), path: PathBuf::from(path) });
        }
    }
    out
}

/// The drivers of `[package.metadata.rt.test-drivers]` in a crate's `Cargo.toml`, by test name.
#[must_use]
pub fn drivers(cargo_toml: &str) -> BTreeMap<String, Vec<String>> {
    manifest::entries(cargo_toml)
        .into_iter()
        .filter(|entry| entry.section == "package.metadata.rt.test-drivers")
        .filter_map(|entry| {
            let words = json::parse(&entry.value).ok()?;
            let words: Vec<String> = words.as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect();
            Some((entry.key, words))
        })
        .collect()
}

/// The step that runs `exe`: on Linux through its driver, with `{bin}` replaced; otherwise, or without a
/// driver, the executable itself.
#[must_use]
pub fn step(exe: &Executable, drivers: &BTreeMap<String, Vec<String>>, on_linux: bool) -> Step {
    let bin = exe.path.display().to_string();
    let driver = drivers.get(&exe.name).filter(|_| on_linux);
    match driver.and_then(|words| words.split_first()) {
        Some((program, args)) => {
            let mut step = Step::new(program, &[], &exe.dir);
            step.args = args.iter().map(|a| a.replace("{bin}", &bin)).collect();
            step
        }
        None => Step::new(&bin, &[], &exe.dir),
    }
}

/// Builds the tests of the workspace (with `cargo_args` after `--workspace`) and runs every executable.
///
/// # Errors
///
/// When the build fails, or with the names of the executables that failed.
pub fn run(root: &Path, shell: &mut dyn Shell, cargo_args: &[String]) -> Result<(), String> {
    let mut build = Command::new("cargo");
    for name in INHERITED_BUILD_ENV {
        build.env_remove(name);
    }
    build.current_dir(root).args(["test", "--workspace"]).args(cargo_args).args(["--no-run", "--message-format=json"]);
    let out = ctx(build.output(), "test: cannot run cargo")?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout);
        let errors: Vec<&str> = text.lines().filter(|l| l.contains("\"level\":\"error\"")).take(5).collect();
        return Err(format!("test: the tests did not build: {}", errors.join("\n")));
    }
    let mut failed = Vec::new();
    for exe in executables(&String::from_utf8_lossy(&out.stdout)) {
        let toml = std::fs::read_to_string(exe.dir.join("Cargo.toml")).unwrap_or_default();
        let step = step(&exe, &drivers(&toml), cfg!(target_os = "linux"));
        if !shell.run(&step)? {
            failed.push(exe.name);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("test: failed: {}", failed.join(", "))) }
}

#[cfg(test)]
mod tests {
    use super::{Executable, drivers, executables, step};
    use std::path::PathBuf;

    #[test]
    fn reads_executables_and_drivers_and_builds_steps() {
        let json = r#"{"profile":{"test":true},"executable":"/t/a-1","manifest_path":"/r/crates/a/Cargo.toml","target":{"name":"a"}}
{"profile":{"test":false},"executable":"/t/b","manifest_path":"/r/crates/a/Cargo.toml","target":{"name":"b"}}
{"profile":{"test":true},"executable":null,"manifest_path":"/r/crates/a/Cargo.toml","target":{"name":"c"}}
not json"#;
        let exes = executables(json);
        assert_eq!(
            exes,
            [Executable { dir: PathBuf::from("/r/crates/a"), name: "a".into(), path: PathBuf::from("/t/a-1") }]
        );
        let toml = "[package]\nname = \"a\"\n\n[package.metadata.rt.test-drivers]\na = [\"python3\", \"d.py\", \"--bin\", \"{bin}\"]\nbad = nope\n";
        let found = drivers(toml);
        assert_eq!(found.len(), 1);
        assert_eq!(step(&exes[0], &found, true).line(), "python3 d.py --bin /t/a-1");
        assert_eq!(step(&exes[0], &std::collections::BTreeMap::new(), true).line(), "/t/a-1");
        // Off Linux a driven program is empty, like every Linux-only test: it runs by itself.
        assert_eq!(step(&exes[0], &found, false).line(), "/t/a-1");
    }
}
