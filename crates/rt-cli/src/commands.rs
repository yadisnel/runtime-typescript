//! The commands of `rt` (040 FR-001): their names, options and help, and the one that runs.

use crate::args::{self, GLOBAL, Invocation, UsageError};
use crate::cmd;

/// The exit codes of every command (040 FR-003).
pub mod exit {
    /// It did what was asked.
    pub const SUCCESS: u8 = 0;
    /// It failed: diagnostics, failing tests.
    pub const FAILURE: u8 = 1;
    /// The arguments are not understood.
    pub const USAGE: u8 = 2;
    /// The configuration is wrong: `rt.toml` is missing or has something wrong.
    pub const CONFIGURATION: u8 = 78;
}

/// An option.
#[derive(Clone, Copy, Debug)]
pub struct OptionSpec {
    /// Its name, with its hyphens.
    pub name: &'static str,
    /// The form of its value; none for a switch.
    pub value: Option<&'static str>,
    /// What it does.
    pub help: &'static str,
}

/// A command.
#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    /// Its name.
    pub name: &'static str,
    /// Its arguments, as the help shows them.
    pub usage: &'static str,
    /// What it does, in one sentence.
    pub summary: &'static str,
    /// Its own options.
    pub options: &'static [OptionSpec],
    /// How many arguments it takes at most.
    pub max_arguments: usize,
    /// What runs it.
    pub run: fn(&Invocation) -> Output,
}

/// What a command prints, and its exit code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// What goes to standard output.
    pub out: String,
    /// What goes to standard error.
    pub err: String,
    /// The exit code.
    pub code: u8,
}

impl Output {
    /// Text for standard output, with success.
    #[must_use]
    pub fn text(out: String) -> Self {
        Self { out, ..Self::default() }
    }

    /// A usage error: what is wrong, and the command that tells the right form.
    #[must_use]
    pub fn usage(error: &UsageError) -> Self {
        let help = error.command.map_or("rt help".to_owned(), |name| format!("rt help {name}"));
        Self { err: format!("error: {}\n\nSee `{help}`.\n", error.message), code: exit::USAGE, ..Self::default() }
    }
}

/// Every command, in the order of the help.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "check",
        usage: "[paths…]",
        summary: "Find the errors of the project without building it.",
        options: &[
            OptionSpec { name: "--format", value: Some("text|json|sarif"), help: "how to print what is found" },
            OptionSpec { name: "--deny-warnings", value: None, help: "fail with warnings too" },
            OptionSpec { name: "--graph", value: None, help: "print the modules and their imports" },
        ],
        max_arguments: usize::MAX,
        run: cmd::check::run,
    },
    CommandSpec {
        name: "explain",
        usage: "<code>",
        summary: "Explain a diagnostic code, with a program that has the error and one that does not.",
        options: &[OptionSpec { name: "--list", value: None, help: "print every code with its summary" }],
        max_arguments: 1,
        run: cmd::explain::run,
    },
    CommandSpec {
        name: "help",
        usage: "[command]",
        summary: "Print the help of a command.",
        options: &[],
        max_arguments: 1,
        run: cmd::help::run,
    },
    CommandSpec {
        name: "version",
        usage: "",
        summary: "Print the version of rt.",
        options: &[],
        max_arguments: 0,
        run: cmd::version::run,
    },
];

/// Runs `rt` with the arguments after its name.
#[must_use]
pub fn run(given: &[String]) -> Output {
    match args::parse(given) {
        Ok(invocation) => (invocation.command.run)(&invocation),
        Err(error) => Output::usage(&error),
    }
}

/// The lines of a list of options, their help aligned.
pub(crate) fn option_lines(options: &[OptionSpec]) -> String {
    let form = |spec: &OptionSpec| spec.value.map_or(spec.name.to_owned(), |value| format!("{} <{value}>", spec.name));
    let width = options.iter().map(|spec| form(spec).len()).max().unwrap_or(0);
    options.iter().map(|spec| format!("  {:width$}  {}\n", form(spec), spec.help)).collect::<Vec<_>>().concat()
}

/// The lines of the options every command takes.
pub(crate) fn global_lines() -> String {
    option_lines(GLOBAL)
}
