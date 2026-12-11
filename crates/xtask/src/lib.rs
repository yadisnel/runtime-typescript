//! Library of `cargo xtask`, so each gate can be tested without a process.

pub mod check_deps;
pub mod import;
pub mod manifest;
pub mod origin;
pub mod origin_doc;
pub mod sha256;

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

/// Runs one command.
///
/// # Errors
///
/// [`Error::Usage`] when no command or an unknown one is given, and [`Error::Failed`] when the gate fails or is not
/// built yet.
pub fn run(args: &[String]) -> Result<(), Error> {
    let Some(command) = args.first() else {
        return Err(Error::Usage("no command given".to_owned()));
    };
    if !COMMANDS.contains(&command.as_str()) {
        return Err(Error::Usage(format!("unknown command `{command}`")));
    }
    match command.as_str() {
        "check-deps" => run_check_deps(&repository_root()),
        "origin" => run_origin(&repository_root(), &args[1..]),
        "import" => run_import(&repository_root(), &args[1..]),
        _ => Err(Error::Failed(format!("`cargo xtask {command}` is not built yet (001)"))),
    }
}

/// `cargo xtask origin --write | --check`.
///
/// # Errors
///
/// [`Error::Usage`] without exactly one of the two flags, and [`Error::Failed`] when the check or the write fails.
pub fn run_origin(root: &std::path::Path, args: &[String]) -> Result<(), Error> {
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
pub fn run_import(root: &std::path::Path, args: &[String]) -> Result<(), Error> {
    let [source, commit_flag, commit, into_flag, into] = args else {
        return Err(Error::Usage("import takes <source> --commit <sha> --into <crate>".to_owned()));
    };
    if commit_flag != "--commit" || into_flag != "--into" {
        return Err(Error::Usage("import takes <source> --commit <sha> --into <crate>".to_owned()));
    }
    let report = import::import(root, std::path::Path::new(source), commit, into).map_err(Error::Failed)?;
    for name in &report.removed_dependencies {
        println!("removed third-party dependency `{name}`: replace it with a workspace crate");
    }
    Ok(())
}

/// Root of the repository: two levels above this crate.
#[must_use]
pub fn repository_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap_or_else(|_| ".".into())
}

/// Runs `check-deps` on `root`, printing one line per finding.
///
/// # Errors
///
/// [`Error::Failed`] with the number of findings, or with the I/O error that stopped the check.
pub fn run_check_deps(root: &std::path::Path) -> Result<(), Error> {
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

#[cfg(test)]
mod tests {
    use super::{COMMANDS, Error, USAGE, run};

    #[test]
    fn no_command_is_a_usage_error() {
        assert_eq!(run(&[]), Err(Error::Usage("no command given".to_owned())));
    }

    #[test]
    fn unknown_command_is_a_usage_error() {
        assert_eq!(run(&["deploy".to_owned()]), Err(Error::Usage("unknown command `deploy`".to_owned())));
    }

    #[test]
    fn every_command_is_listed_in_the_usage() {
        for command in COMMANDS {
            assert!(USAGE.contains(command), "{command} missing from USAGE");
        }
    }

    #[test]
    fn a_known_command_not_built_yet_fails() {
        assert!(matches!(run(&["ci".to_owned()]), Err(Error::Failed(_))));
    }

    #[test]
    fn check_deps_passes_on_this_repository() {
        assert_eq!(run(&["check-deps".to_owned()]), Ok(()));
    }

    #[test]
    fn origin_and_import_usage_errors() {
        let root = super::repository_root();
        assert!(matches!(super::run_origin(&root, &[]), Err(Error::Usage(_))));
        assert!(matches!(super::run_import(&root, &["x".to_owned()]), Err(Error::Usage(_))));
        let wrong: Vec<String> = ["s", "--sha", "c", "--into", "n"].map(str::to_owned).into();
        assert!(matches!(super::run_import(&root, &wrong), Err(Error::Usage(_))));
        let missing: Vec<String> = ["/no/such", "--commit", "c", "--into", "rt-none"].map(str::to_owned).into();
        assert!(matches!(super::run_import(&root, &missing), Err(Error::Failed(_))));
        assert_eq!(super::run_origin(&root, &["--check".to_owned()]), Ok(()));
    }

    #[test]
    fn check_deps_reports_an_unreadable_root() {
        let missing = std::env::temp_dir().join("rt-no-such-repository");
        assert!(matches!(super::run_check_deps(&missing), Err(Error::Failed(m)) if m.starts_with("check-deps: ")));
    }

    #[test]
    fn check_deps_counts_findings() {
        let root = std::env::temp_dir().join(format!("rt-xtask-lib-{}", std::process::id()));
        std::fs::create_dir_all(root.join("docs")).expect("dir");
        std::fs::write(root.join("Cargo.lock"), "[[package]]\nname = \"x\"\nsource = \"r\"\n").expect("lock");
        std::fs::write(root.join("docs/origin.md"), "").expect("origin");
        assert_eq!(super::run_check_deps(&root), Err(Error::Failed("check-deps: 1 findings".to_owned())));
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}
