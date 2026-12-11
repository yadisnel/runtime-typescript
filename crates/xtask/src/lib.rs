//! Library of `cargo xtask`, so each gate can be tested without a process.

pub mod check_deps;
pub mod ci;
pub mod gates;
pub mod import;
pub mod manifest;
pub mod origin;
pub mod origin_doc;
pub mod sha256;
pub mod suites;

use std::path::{Path, PathBuf};

use gates::{Shell, System};

/// Help text printed on a usage error.
pub const USAGE: &str = "usage: cargo xtask <command>\n\ncommands: ci, fmt, lint, check-deps, test, coverage, miri, \
fuzz, origin, import, specs, strict-suite, differential, bench-reference, check-workflows, check-pinned";

/// Commands of the contract `xtask-cli.md` of 001, in the order of `USAGE`.
pub const COMMANDS: &[&str] = &[
    "ci",
    "fmt",
    "lint",
    "check-deps",
    "test",
    "coverage",
    "miri",
    "fuzz",
    "origin",
    "import",
    "specs",
    "strict-suite",
    "differential",
    "bench-reference",
    "check-workflows",
    "check-pinned",
];

/// Why a command failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The arguments are wrong; the usage is printed.
    Usage(String),
    /// The gate ran and failed.
    Failed(String),
}

/// Runs one command on this repository with the machine's shell.
///
/// # Errors
///
/// [`Error::Usage`] for a missing or unknown command or wrong arguments, [`Error::Failed`] when the gate fails.
pub fn run(args: &[String]) -> Result<(), Error> {
    run_in(&repository_root(), &mut System, args)
}

/// Runs one command on the repository at `root` with `shell`.
///
/// # Errors
///
/// As [`run`].
pub fn run_in(root: &Path, shell: &mut dyn Shell, args: &[String]) -> Result<(), Error> {
    let Some(command) = args.first() else {
        return Err(Error::Usage("no command given".to_owned()));
    };
    if !COMMANDS.contains(&command.as_str()) {
        return Err(Error::Usage(format!("unknown command `{command}`")));
    }
    let rest = &args[1..];
    let steps = |list: Vec<gates::Step>, shell: &mut dyn Shell| gates::run_all(shell, &list).map_err(Error::Failed);
    match command.as_str() {
        "fmt" => steps(gates::fmt(root), shell),
        "lint" => steps(gates::lint(root).map_err(|e| Error::Failed(format!("lint: {e}")))?, shell),
        "test" => steps(gates::test(root, parse_target(rest)?), shell),
        "miri" => run_miri(root, shell),
        "specs" => steps(gates::specs(root), shell),
        "check-deps" => run_check_deps(root),
        "origin" => run_origin(root, rest),
        "import" => run_import(root, rest),
        "ci" => run_ci(root, shell, rest),
        name => run_suite_or_pending(root, shell, name),
    }
}

fn parse_target(args: &[String]) -> Result<Option<rt_names::Target>, Error> {
    match args {
        [] => Ok(None),
        [flag, name] if flag == "--target" => rt_names::Target::from_name(name)
            .map(Some)
            .ok_or_else(|| Error::Usage(format!("unknown target `{name}`: use linux-x64 or linux-arm64"))),
        _ => Err(Error::Usage("test takes [--target linux-x64|linux-arm64]".to_owned())),
    }
}

fn run_miri(root: &Path, shell: &mut dyn Shell) -> Result<(), Error> {
    let steps = gates::miri(root);
    if steps.is_empty() {
        println!("miri: no crate yet ({} arrive with 002, 010 and 011)", gates::MIRI_CRATES.join(", "));
        return Ok(());
    }
    gates::run_all(shell, &steps).map_err(Error::Failed)
}

fn run_suite_or_pending(root: &Path, shell: &mut dyn Shell, name: &str) -> Result<(), Error> {
    match suites::plan(root, name) {
        Some(suites::Plan::NoSuiteYet(message)) => {
            println!("{message}");
            Ok(())
        }
        Some(suites::Plan::Run(steps)) => gates::run_all(shell, &steps).map_err(Error::Failed),
        None => Err(Error::Failed(format!("`cargo xtask {name}` is not built yet (001)"))),
    }
}

fn run_ci(root: &Path, shell: &mut dyn Shell, args: &[String]) -> Result<(), Error> {
    let gates = match args {
        [] => ci::FULL,
        [flag] if flag == "--quick" => &ci::FULL[..ci::QUICK_LEN],
        _ => return Err(Error::Usage("ci takes [--quick]".to_owned())),
    };
    let outcomes = ci::run(gates, |name, gate_args| {
        let mut line = vec![name.to_owned()];
        line.extend(gate_args.iter().map(|a| (*a).to_owned()));
        run_in(root, shell, &line).map_err(|error| match error {
            Error::Usage(m) | Error::Failed(m) => m,
        })
    });
    print!("{}", ci::summary(&outcomes));
    let report = root.join("target/xtask");
    std::fs::create_dir_all(&report)
        .and_then(|()| std::fs::write(report.join("ci.json"), ci::json(&outcomes)))
        .map_err(|e| Error::Failed(format!("ci: {e}")))?;
    match outcomes.iter().find_map(|o| o.error.as_ref().map(|e| (o.name, e))) {
        Some((name, error)) => Err(Error::Failed(format!("ci: gate `{name}` failed: {error}"))),
        None => Ok(()),
    }
}

/// `cargo xtask origin --write | --check`.
///
/// # Errors
///
/// [`Error::Usage`] without exactly one of the two flags, and [`Error::Failed`] when the check or the write fails.
pub fn run_origin(root: &Path, args: &[String]) -> Result<(), Error> {
    match args {
        [flag] if flag == "--write" => origin::write(root).map_err(Error::Failed),
        [flag] if flag == "--check" => origin::check(root).map_err(Error::Failed),
        _ => Err(Error::Usage("origin takes --write or --check".to_owned())),
    }
}

/// `cargo xtask import <source> --commit <sha> --into <crate>`.
///
/// # Errors
///
/// [`Error::Usage`] when the arguments do not have that shape, and [`Error::Failed`] when the import fails.
pub fn run_import(root: &Path, args: &[String]) -> Result<(), Error> {
    let usage = || Error::Usage("import takes <source> --commit <sha> --into <crate>".to_owned());
    let [source, commit_flag, commit, into_flag, into] = args else {
        return Err(usage());
    };
    if commit_flag != "--commit" || into_flag != "--into" {
        return Err(usage());
    }
    let report = import::import(root, Path::new(source), commit, into).map_err(Error::Failed)?;
    for name in &report.removed_dependencies {
        println!("removed third-party dependency `{name}`: replace it with a workspace crate");
    }
    Ok(())
}

/// Root of the repository: two levels above this crate.
#[must_use]
pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap_or_else(|_| ".".into())
}

/// Runs `check-deps` on `root`, printing one line per finding.
///
/// # Errors
///
/// [`Error::Failed`] with the number of findings, or with the I/O error that stopped the check.
pub fn run_check_deps(root: &Path) -> Result<(), Error> {
    let findings = check_deps::check(root).map_err(|error| Error::Failed(format!("check-deps: {error}")))?;
    for finding in &findings {
        eprintln!("{finding}");
    }
    if findings.is_empty() {
        println!("check-deps: OK");
        Ok(())
    } else {
        Err(Error::Failed(format!("check-deps: {} findings", findings.len())))
    }
}
