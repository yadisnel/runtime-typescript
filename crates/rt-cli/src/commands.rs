//! The commands of `rt` (040 FR-001): their names, options and help, and the one that runs.

use std::io::{self, Write as _};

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
    /// The machine lacks something: a tool, a permission.
    pub const ENVIRONMENT: u8 = 3;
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
    /// Prints it.
    ///
    /// # Errors
    ///
    /// When nobody reads one of the two outputs any more; the other one is written all the same.
    pub fn print(&self) -> io::Result<()> {
        let err = io::stderr().write_all(self.err.as_bytes());
        io::stdout().write_all(self.out.as_bytes()).and(io::stdout().flush()).and(err)
    }

    /// Text for standard output, with success.
    #[must_use]
    pub fn text(out: String) -> Self {
        Self { out, ..Self::default() }
    }

    /// A message for the person, with success.
    #[must_use]
    pub fn note(err: String) -> Self {
        Self { err, ..Self::default() }
    }

    /// An error of one line.
    #[must_use]
    pub fn error(message: &str, code: u8) -> Self {
        Self { err: format!("error: {message}\n"), code, ..Self::default() }
    }

    /// A usage error: what is wrong, and the command that tells the right form.
    #[must_use]
    pub fn usage(error: &UsageError) -> Self {
        let help = error.command.map_or("rt help".to_owned(), |name| format!("rt help {name}"));
        Self { err: format!("error: {}\n\nSee `{help}`.\n", error.message), code: exit::USAGE, ..Self::default() }
    }
}

/// The option of the commands that write a project.
const TEMPLATE: OptionSpec =
    OptionSpec { name: "--template", value: Some("name"), help: "what the project starts with: minimal" };

const BUILD: &[OptionSpec] = &[
    OptionSpec { name: "--target", value: Some("linux-x64|linux-arm64"), help: "the machine where it runs" },
    OptionSpec { name: "--libc", value: Some("musl|gnu"), help: "the C library: inside, or that of the system" },
    OptionSpec { name: "--cpu", value: Some("level"), help: "the level of the processor, instead of `build.cpu`" },
    OptionSpec { name: "--strip", value: None, help: "leave out the symbols and the debugging information" },
    OptionSpec { name: "--split-debuginfo", value: None, help: "put the debugging information in its own file" },
    OptionSpec { name: "--out", value: Some("dir"), help: "the folder of the results, instead of `dist`" },
    OptionSpec { name: "--emit", value: Some("ir|clif"), help: "write that form of each module to `.rt`, and stop" },
    OptionSpec { name: "--explain", value: Some("file:line"), help: "print what the compiler decides there, and stop" },
    OptionSpec { name: "--explain-comptime", value: None, help: "print the calls of `comptime` and what they read" },
    OptionSpec { name: "--timings", value: None, help: "print the time of each stage and of each module" },
    OptionSpec { name: "--format", value: Some("text|json|sarif"), help: "how to print what is found" },
];

/// Every command, in the order of the help.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "new",
        usage: "<name>",
        summary: "Create a project in a new folder.",
        options: &[
            TEMPLATE,
            OptionSpec { name: "--no-git", value: None, help: "do not make a git repository" },
            OptionSpec { name: "--registry", value: Some("url"), help: "the registry of its packages" },
        ],
        max_arguments: 1,
        run: cmd::new::run,
    },
    CommandSpec {
        name: "init",
        usage: "",
        summary: "Add to this folder the files of a project that it lacks.",
        options: &[TEMPLATE],
        max_arguments: 0,
        run: cmd::new::init,
    },
    CommandSpec {
        name: "check",
        usage: "[paths…]",
        summary: "Find the errors of the project without building it.",
        options: &[
            OptionSpec { name: "--format", value: Some("text|json|sarif"), help: "how to print what is found" },
            OptionSpec { name: "--deny-warnings", value: None, help: "fail with warnings too" },
            OptionSpec { name: "--graph", value: None, help: "print the modules and their imports" },
            OptionSpec { name: "--watch", value: None, help: "check again after each change" },
        ],
        max_arguments: usize::MAX,
        run: cmd::check::run,
    },
    CommandSpec {
        name: "build",
        usage: "",
        summary: "Build the executable of the project.",
        options: BUILD,
        max_arguments: 0,
        run: cmd::build::run,
    },
    CommandSpec {
        name: "debug",
        usage: "<app> [-- args…]",
        summary: "Start a debugger on an executable that rt built.",
        options: &[OptionSpec { name: "--lldb", value: None, help: "use lldb instead of gdb" }],
        max_arguments: 1,
        run: cmd::debug::run,
    },
    CommandSpec {
        name: "fix",
        usage: "[paths…]",
        summary: "Make the rewrites that the diagnostics of the project propose.",
        options: &[],
        max_arguments: usize::MAX,
        run: cmd::fix::run,
    },
    CommandSpec {
        name: "fmt",
        usage: "[paths…]",
        summary: "Write the source files in the style of rt.",
        options: &[
            OptionSpec { name: "--check", value: None, help: "list the files that are not formatted, and fail" },
            OptionSpec { name: "--stdin", value: None, help: "format the standard input to the standard output" },
        ],
        max_arguments: usize::MAX,
        run: cmd::fmt::run,
    },
    CommandSpec {
        name: "lint",
        usage: "[paths…]",
        summary: "Find the mistakes that are not errors of the language.",
        options: &[
            OptionSpec { name: "--fix", value: None, help: "make the rewrites that the findings propose" },
            OptionSpec { name: "--format", value: Some("text|json|sarif"), help: "how to print what is found" },
            OptionSpec { name: "--deny-warnings", value: None, help: "fail with warnings too" },
        ],
        max_arguments: usize::MAX,
        run: cmd::lint::run,
    },
    CommandSpec {
        name: "lsp",
        usage: "",
        summary: "Serve an editor over the standard input and output.",
        options: &[OptionSpec { name: "--stdio", value: None, help: "the same, for the editors that ask for it" }],
        max_arguments: 0,
        run: cmd::lsp::run,
    },
    CommandSpec {
        name: "mcp",
        usage: "",
        summary: "Serve a coding agent: check the project, explain errors, search the documentation.",
        options: &[OptionSpec {
            name: "--http",
            value: Some("address"),
            help: "serve over HTTP at that address of this machine, such as 127.0.0.1:7777",
        }],
        max_arguments: 0,
        run: cmd::mcp::run,
    },
    CommandSpec {
        name: "explain",
        usage: "<code>",
        summary: "Explain a diagnostic code, with a program that has the error and one that does not.",
        options: &[
            OptionSpec { name: "--list", value: None, help: "print every code with its summary" },
            OptionSpec { name: "--from", value: Some("api"), help: "print what an API of another framework is in rt" },
        ],
        max_arguments: 1,
        run: cmd::explain::run,
    },
    CommandSpec {
        name: "run",
        usage: "<script.ts> [-- args...]",
        summary: "Compile a script and run it with the arguments after `--`.",
        options: &[],
        max_arguments: 1,
        run: cmd::run::run,
    },
    CommandSpec {
        name: "clean",
        usage: "",
        summary: "Remove what rt keeps to build the project faster.",
        options: &[OptionSpec {
            name: "--global",
            value: None,
            help: "remove what it keeps for every project instead",
        }],
        max_arguments: 0,
        run: cmd::clean::run,
    },
    CommandSpec {
        name: "doctor",
        usage: "",
        summary: "Look for what this machine lacks to build and run programs.",
        options: &[],
        max_arguments: 0,
        run: cmd::doctor::run,
    },
    CommandSpec {
        name: "info",
        usage: "",
        summary: "Print the toolchain, its caches and the configuration of the project.",
        options: &[OptionSpec { name: "--json", value: None, help: "print it as one JSON value" }],
        max_arguments: 0,
        run: cmd::info::run,
    },
    CommandSpec {
        name: "agents",
        usage: "update",
        summary: "Write again the instructions of rt for coding agents.",
        options: &[],
        max_arguments: 1,
        run: cmd::agents::run,
    },
    CommandSpec {
        name: "rtx",
        usage: "list",
        summary: "List the experimental modules of this version of rt.",
        options: &[],
        max_arguments: 1,
        run: cmd::rtx::run,
    },
    CommandSpec {
        name: "completions",
        usage: "bash|zsh|fish",
        summary: "Print the script with which a shell completes the commands of rt.",
        options: &[],
        max_arguments: 1,
        run: cmd::completions::run,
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
