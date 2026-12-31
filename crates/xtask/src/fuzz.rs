//! `cargo xtask fuzz`: coverage-guided fuzzing of the targets in `fuzz/targets/`, with seed corpora in
//! `fuzz/corpus/<target>/` and minimized crashes kept in `fuzz/regressions/<target>/`.
//!
//! A target is a file with `pub fn fuzz(data: &[u8])` and a first line `//! crates: <crate>, …` naming the
//! workspace crates it calls. One that compiles a program first does it in `pub fn prepare()`, which runs before
//! the time of the inputs counts. `xtask` wraps it in a generated crate under `target/fuzz/` (outside the workspace, the
//! one place the `LLVMFuzzerTestOneInput` entry point and its pointer read live), built on the stable compiler with
//! the `SanitizerCoverage` passes and linked with libFuzzer.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::check_deps::files;
use crate::gates::{INHERITED_BUILD_ENV, NIGHTLY};
use crate::{ctx, libfuzzer, sha256};

/// Stable codegen options that instrument a build for libFuzzer.
pub const SANCOV: &[&str] = &[
    "-Cpasses=sancov-module",
    "-Cllvm-args=-sanitizer-coverage-level=4",
    "-Cllvm-args=-sanitizer-coverage-inline-8bit-counters",
    "-Cllvm-args=-sanitizer-coverage-pc-table",
    "-Cllvm-args=-sanitizer-coverage-trace-compares",
    "-Cdebug-assertions",
    "-Coverflow-checks",
    "--cfg=fuzzing",
];

/// Names of the targets in `fuzz/targets/`, sorted.
///
/// # Errors
///
/// When the folder cannot be listed.
pub fn targets(root: &Path) -> Result<Vec<String>, String> {
    let list = ctx(files(&root.join("fuzz/targets")), "fuzz")?;
    Ok(list
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e == "rs"))
        .filter_map(|f| f.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .collect())
}

/// The crate that loads machine code of a back end and calls it.
const MACHINE_CODE: &str = "rtc-codegen-harness";

/// The targets that Miri can run: those that load no machine code, which Miri does not interpret.
///
/// # Errors
///
/// When a target cannot be read.
pub fn miri_targets(root: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for name in targets(root)? {
        let target = root.join("fuzz/targets").join(format!("{name}.rs"));
        let source = ctx(std::fs::read_to_string(&target), target.display())?;
        if !crates_of(&source).iter().any(|name| name == MACHINE_CODE) {
            out.push(name);
        }
    }
    Ok(out)
}

/// The workspace crates that the first line of a target names.
#[must_use]
pub fn crates_of(source: &str) -> Vec<String> {
    let header = source.lines().find_map(|l| l.strip_prefix("//! crates:")).unwrap_or_default();
    header.split(',').map(str::trim).filter(|c| !c.is_empty()).map(str::to_owned).collect()
}

/// Writes the wrapper crate of `name` (`replay` builds a plain binary that runs the target on files) and returns its
/// manifest path.
fn generate(root: &Path, name: &str, replay: bool) -> Result<PathBuf, String> {
    let target = root.join("fuzz/targets").join(format!("{name}.rs"));
    let source = ctx(std::fs::read_to_string(&target), target.display())?;
    let kind = if replay { "replay" } else { "fuzz" };
    let dir = root.join("target/fuzz/crates").join(format!("{name}-{kind}"));
    ctx(std::fs::create_dir_all(dir.join("src")), "fuzz")?;
    let mut manifest = format!(
        "[package]\nname = \"rt-fuzz-{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n[workspace]\n\n[dependencies]\n"
    );
    for krate in crates_of(&source) {
        let _ = writeln!(manifest, "{krate} = {{ path = \"{}\" }}", root.join("crates").join(&krate).display());
    }
    let is_prepared = source.contains(PREPARE);
    let prepare = if is_prepared { "    target::prepare();\n" } else { "" };
    let initialize = if is_prepared { INITIALIZE } else { "" };
    let main = if replay {
        format!(
            "#[path = \"{}\"]\nmod target;\n\nfn main() {{\n    let limit = std::env::var(\"{LIMIT_ENV}\").ok().and_then(|s| s.parse::<u64>().ok());\n{prepare}    for path in std::env::args().skip(1) {{\n        let data = std::fs::read(&path).expect(\"input\");\n        eprintln!(\"replay {{path}}\");\n        let start = std::time::Instant::now();\n        target::fuzz(&data);\n        if let Some(limit) = limit {{\n            assert!(start.elapsed().as_secs() < limit, \"replay {{path}} took more than {{limit}} s\");\n        }}\n    }}\n}}\n",
            target.display()
        )
    } else {
        format!(
            "#![no_main]\n\n#[path = \"{}\"]\nmod target;\n\n#[unsafe(no_mangle)]\npub extern \"C\" fn LLVMFuzzerTestOneInput(data: *const u8, size: usize) -> i32 {{\n    let input = if size == 0 {{ &[][..] }} else {{ unsafe {{ std::slice::from_raw_parts(data, size) }} }};\n    target::fuzz(input);\n    0\n}}\n{initialize}",
            target.display()
        )
    };
    ctx(std::fs::write(dir.join("Cargo.toml"), manifest), "fuzz")?;
    ctx(std::fs::write(dir.join("src/main.rs"), main), "fuzz")?;
    Ok(dir.join("Cargo.toml"))
}

fn cargo(root: &Path, toolchain: Option<&str>) -> Command {
    let mut command = Command::new("cargo");
    for name in INHERITED_BUILD_ENV {
        command.env_remove(name);
    }
    if let Some(toolchain) = toolchain {
        command.arg(format!("+{toolchain}"));
    }
    command.current_dir(root).env("CARGO_TARGET_DIR", root.join("target/fuzz/build"));
    command
}

fn status(command: &mut Command, what: &str) -> Result<bool, String> {
    Ok(ctx(command.status(), format!("fuzz: cannot run {what}"))?.success())
}

fn build(root: &Path, cache: &Path, name: &str) -> Result<PathBuf, String> {
    let library = libfuzzer::ensure(&crate::repository_root(), cache)?;
    let manifest = generate(root, name, false)?;
    let mut flags: Vec<String> = SANCOV.iter().map(|f| (*f).to_owned()).collect();
    flags.push(format!("-Clink-arg={}", library.display()));
    flags.extend(libfuzzer::link_libs().iter().map(|lib| format!("-Clink-arg={lib}")));
    let mut command = cargo(root, None);
    command.args(["build", "--release", "--quiet", "--manifest-path"]).arg(&manifest).env("RUSTFLAGS", flags.join(" "));
    let out = ctx(command.output(), "fuzz: cannot run cargo build")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect();
        return Err(format!("fuzz: target `{name}` failed to build:\n{}", tail.join("\n")));
    }
    Ok(root.join("target/fuzz/build/release").join(format!("rt-fuzz-{name}")))
}

fn inputs(root: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
    let mut all = ctx(files(&root.join("fuzz/corpus").join(name)), "fuzz")?;
    all.extend(ctx(files(&root.join("fuzz/regressions").join(name)), "fuzz")?);
    Ok(all)
}

/// The longest an input may run, in seconds, in fuzzing and in the replay of the regressions: a slower one is a
/// failure, saved like a crash.
pub const TIMEOUT_SECONDS: u32 = 10;
/// The environment variable that gives the replay its time limit; Miri's replay runs without one.
const LIMIT_ENV: &str = "RT_FUZZ_REPLAY_LIMIT";
/// How a target declares what it does once before its first input.
const PREPARE: &str = "\npub fn prepare() {";
/// What libFuzzer calls before its clock starts. On macOS it looks the function up by its name, so nothing in the program
/// refers to it and the linker would leave it out.
const INITIALIZE: &str = "\n#[unsafe(no_mangle)]\npub extern \"C\" fn LLVMFuzzerInitialize(_: *mut i32, _: *mut *mut *mut u8) -> i32 {\n    target::prepare();\n    0\n}\n\n#[used]\nstatic KEPT: extern \"C\" fn(*mut i32, *mut *mut *mut u8) -> i32 = LLVMFuzzerInitialize;\n";

/// Fuzzes `name` for `seconds` with the time limit [`TIMEOUT_SECONDS`]; see [`run_limited`].
///
/// # Errors
///
/// As [`run_limited`].
pub fn run(root: &Path, cache: &Path, name: &str, seconds: u32) -> Result<(), String> {
    run_limited(root, cache, name, seconds, TIMEOUT_SECONDS)
}

/// Fuzzes `name` for `seconds`. On a crash, minimizes it, saves it in `fuzz/regressions/<name>/` and fails naming it;
/// an input that runs longer than `timeout` seconds is saved as it is, since each attempt to minimize it would take as
/// long.
///
/// # Errors
///
/// A build failure, or the crash or slow input with the path of its saved regression input.
pub fn run_limited(root: &Path, cache: &Path, name: &str, seconds: u32, timeout: u32) -> Result<(), String> {
    if !targets(root)?.iter().any(|t| t == name) {
        return Err(format!("fuzz: no target `{name}` in fuzz/targets/"));
    }
    let binary = build(root, cache, name)?;
    let work = root.join("target/fuzz/work").join(name);
    let artifacts = root.join("target/fuzz/artifacts").join(name);
    let _ = std::fs::remove_dir_all(&artifacts);
    ctx(std::fs::create_dir_all(&work).and_then(|()| std::fs::create_dir_all(&artifacts)), "fuzz")?;
    let corpus = root.join("fuzz/corpus").join(name);
    let mut command = Command::new(&binary);
    command
        .arg(&work)
        .arg(format!("-max_total_time={seconds}"))
        .arg(format!("-timeout={timeout}"))
        .arg(format!("-artifact_prefix={}/", artifacts.display()));
    if corpus.is_dir() {
        command.arg(&corpus);
    }
    if status(&mut command, "the fuzzer")? {
        return Ok(());
    }
    let crash =
        ctx(files(&artifacts), "fuzz")?.into_iter().next().ok_or("fuzz: the fuzzer failed without a crash input")?;
    let slow = crash.file_name().is_some_and(|f| f.to_string_lossy().starts_with("timeout-"));
    if slow {
        let rel = save(root, name, &ctx(std::fs::read(&crash), "fuzz")?)?;
        return Err(format!(
            "fuzz: `{name}` ran an input for more than {timeout} s; the input is saved as {rel} and replayed by every run until it is fixed"
        ));
    }
    let minimized = artifacts.join("minimized");
    let _ = Command::new(&binary)
        .arg("-minimize_crash=1")
        .arg("-runs=20000")
        .arg(format!("-exact_artifact_path={}", minimized.display()))
        .arg(&crash)
        .output();
    let chosen = [minimized, crash.clone()].into_iter().find(|path| path.is_file()).unwrap_or(crash);
    let rel = save(root, name, &ctx(std::fs::read(&chosen), "fuzz")?)?;
    Err(format!("fuzz: `{name}` crashed; the input is saved as {rel} and replayed by every run until it is fixed"))
}

/// Saves a failing input in `fuzz/regressions/<name>/` under the start of its SHA-256 and returns its path from `root`.
fn save(root: &Path, name: &str, input: &[u8]) -> Result<String, String> {
    let saved = root.join("fuzz/regressions").join(name).join(&sha256::hex(input)[..16]);
    ctx(std::fs::create_dir_all(saved.parent().unwrap_or(root)).and_then(|()| std::fs::write(&saved, input)), "fuzz")?;
    Ok(saved.strip_prefix(root).unwrap_or(&saved).display().to_string())
}

/// Runs the corpus and the saved regressions of `name` through the target without fuzzing, each input within
/// [`TIMEOUT_SECONDS`].
///
/// # Errors
///
/// When the build fails or an input makes the target fail.
pub fn replay(root: &Path, name: &str) -> Result<(), String> {
    replay_limited(root, name, TIMEOUT_SECONDS)
}

/// [`replay`] where an input that runs `timeout` seconds or more fails.
///
/// # Errors
///
/// As [`replay`].
pub fn replay_limited(root: &Path, name: &str, timeout: u32) -> Result<(), String> {
    replay_with(root, name, None, Some(timeout))
}

/// [`replay`] under Miri with the pinned nightly, for the unsafe code the target reaches.
///
/// # Errors
///
/// As [`replay`].
pub fn replay_miri(root: &Path, name: &str) -> Result<(), String> {
    replay_with(root, name, Some(NIGHTLY), None)
}

fn replay_with(root: &Path, name: &str, miri: Option<&str>, timeout: Option<u32>) -> Result<(), String> {
    let manifest = generate(root, name, true)?;
    let inputs = inputs(root, name)?;
    let mut command = cargo(root, miri);
    if miri.is_some() {
        // The replay reads its inputs from files, which Miri's isolation refuses by default.
        command.arg("miri").env("MIRIFLAGS", "-Zmiri-disable-isolation");
    }
    if let Some(timeout) = timeout {
        command.env(LIMIT_ENV, timeout.to_string());
    }
    command.args(["run", "--quiet", "--manifest-path"]).arg(&manifest).arg("--").args(&inputs);
    if status(&mut command, "the replay")? {
        Ok(())
    } else {
        Err(format!("fuzz: `{name}` fails on one of its corpus or regression inputs"))
    }
}

#[cfg(test)]
mod tests {
    use super::crates_of;

    #[test]
    fn reads_the_crates_header() {
        assert_eq!(crates_of("//! crates: a, b\nfn x() {}\n"), ["a", "b"]);
        assert!(crates_of("fn x() {}\n").is_empty());
    }
}
