//! Library of `cargo xtask`, so each gate can be tested without a process.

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
    Err(Error::Failed(format!("`cargo xtask {command}` is not built yet (001)")))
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
}
