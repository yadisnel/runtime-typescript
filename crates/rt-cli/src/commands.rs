//! The commands of `rt`: their names, options and help, and the one that runs.

use std::io::{self, Write as _};

use crate::args::{self, GLOBAL, Invocation, UsageError};
use crate::cmd;

/// The exit codes of every command.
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
const TEMPLATE: OptionSpec = OptionSpec {
    name: "--template",
    value: Some("name"),
    help: "what the project starts with: minimal, api, fullstack",
};

/// The options of the commands that work on the members of a workspace.
const MEMBER: OptionSpec = OptionSpec { name: "-p", value: Some("member"), help: "the member of the workspace to use" };
const WORKSPACE: OptionSpec =
    OptionSpec { name: "--workspace", value: None, help: "use every member of the workspace" };
const AFFECTED: OptionSpec = OptionSpec {
    name: "--affected",
    value: Some("commit"),
    help: "use the members changed since that commit, and those that need them",
};
const REGISTRY: OptionSpec =
    OptionSpec { name: "--registry", value: Some("name"), help: "a registry of `[registries]`" };
const JSON: OptionSpec = OptionSpec { name: "--json", value: None, help: "print it as one JSON value" };

const BUILD: &[OptionSpec] = &[
    MEMBER,
    WORKSPACE,
    OptionSpec { name: "--target", value: Some("linux-x64|linux-arm64"), help: "the machine where it runs" },
    OptionSpec { name: "--libc", value: Some("musl|gnu"), help: "the C library: inside, or that of the system" },
    OptionSpec { name: "--cpu", value: Some("level"), help: "the level of the processor, instead of `build.cpu`" },
    OptionSpec { name: "--release", value: None, help: "make the program that is published, with LLVM" },
    OptionSpec { name: "--lto", value: Some("full|thin"), help: "how a release build optimizes the modules together" },
    OptionSpec {
        name: "--pgo-generate",
        value: None,
        help: "make a release build that writes its profile when it ends",
    },
    OptionSpec { name: "--pgo", value: Some("file"), help: "make a release build for the runs of that profile" },
    OptionSpec { name: "--strip", value: None, help: "leave out the symbols and the debugging information" },
    OptionSpec { name: "--split-debuginfo", value: None, help: "put the debugging information in its own file" },
    OptionSpec { name: "--out", value: Some("dir"), help: "the folder of the results, instead of `dist`" },
    OptionSpec {
        name: "--static",
        value: None,
        help: "write the site as files in `dist/static`, for a host without programs",
    },
    OptionSpec { name: "--cdn", value: Some("url"), help: "where the assets are served from, instead of the program" },
    OptionSpec {
        name: "--emit",
        value: Some("ir|clif|llvm|asm"),
        help: "write that form of each module to `.rt`, and stop",
    },
    OptionSpec { name: "--explain", value: Some("file:line"), help: "print what the compiler decides there, and stop" },
    OptionSpec { name: "--explain-comptime", value: None, help: "print the calls of `comptime` and what they read" },
    OptionSpec {
        name: "--keep",
        value: Some("package"),
        help: "compile all that the package exports, also what the program does not use",
    },
    OptionSpec { name: "--timings", value: None, help: "print the time of each stage and of each module" },
    OptionSpec { name: "--analyze", value: None, help: "write what takes the room of the program to `analyze.html`" },
    OptionSpec { name: "--format", value: Some("text|json|sarif"), help: "how to print what is found" },
];

const TEST: &[OptionSpec] = &[
    OptionSpec { name: "--filter", value: Some("pattern"), help: "run the tests whose name the pattern finds" },
    OptionSpec { name: "--tags", value: Some("a,b"), help: "run the tests with one of these tags" },
    OptionSpec { name: "--doc", value: None, help: "run the examples of the documentation instead" },
    OptionSpec { name: "--seed", value: Some("number"), help: "repeat the order and the chance of another run" },
    OptionSpec { name: "--release", value: None, help: "compile them as the program that is published" },
    OptionSpec { name: "-u", value: None, help: "write the snapshots that change" },
    OptionSpec { name: "--coverage", value: None, help: "write what they run of the code to `.rt/coverage`" },
    OptionSpec { name: "--watch", value: None, help: "run them again after each change" },
    OptionSpec { name: "--json", value: None, help: "print the results as one JSON value" },
    OptionSpec { name: "--cores", value: Some("n"), help: "how many files run at once" },
];

const BENCH: &[OptionSpec] = &[
    OptionSpec { name: "--filter", value: Some("pattern"), help: "run the benchmarks whose name the pattern finds" },
    OptionSpec { name: "--save", value: Some("name"), help: "keep this run with a name" },
    OptionSpec { name: "--compare", value: Some("name"), help: "compare with that run instead of the last one" },
    OptionSpec { name: "--json", value: None, help: "print the results as one JSON value" },
];

const DOC: &[OptionSpec] = &[
    OptionSpec { name: "--open", value: None, help: "open the first page" },
    OptionSpec {
        name: "--out",
        value: Some("path"),
        help: "the folder of the pages, instead of `.rt/doc`, or the file of `--openapi`",
    },
    OptionSpec {
        name: "--json",
        value: None,
        help: "print it as one JSON value, or write it in the folder of `--out`",
    },
    OptionSpec { name: "--llms", value: None, help: "write `llms.txt` and `llms-full.txt` for coding agents" },
    OptionSpec { name: "--openapi", value: None, help: "write the OpenAPI document of the routes and the functions" },
    OptionSpec { name: "--private", value: None, help: "document what is not exported too" },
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
        name: "migrate",
        usage: "<folder>",
        summary: "Convert a project of another framework into a new project.",
        options: &[
            OptionSpec {
                name: "--from",
                value: Some("name"),
                help: "the framework of the project: express, next or remix",
            },
            OptionSpec { name: "--out", value: Some("folder"), help: "the folder of the new project" },
            OptionSpec { name: "--report", value: Some("file"), help: "where the report goes" },
        ],
        max_arguments: 1,
        run: cmd::migrate::run,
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
            OptionSpec { name: "--boundaries", value: None, help: "check only what the modules import" },
            OptionSpec { name: "--security", value: None, help: "print the settings that protect the program" },
            OptionSpec { name: "--seo", value: None, help: "find the pages with the same canonical URL too" },
            OptionSpec {
                name: "--explain",
                value: Some("file"),
                help: "with `--boundaries`, print the layer of a file",
            },
            MEMBER,
            WORKSPACE,
            AFFECTED,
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
        name: "add",
        usage: "<name[@version]>…",
        summary: "Add packages to the project.",
        options: &[
            OptionSpec { name: "--dev", value: None, help: "add them for the tests only" },
            OptionSpec { name: "--path", value: Some("dir"), help: "the folder of the package" },
            OptionSpec { name: "--git", value: Some("url"), help: "the repository of the package" },
            OptionSpec { name: "--tag", value: Some("name"), help: "the tag of the repository" },
            OptionSpec { name: "--rev", value: Some("commit"), help: "the commit of the repository" },
            OptionSpec { name: "--branch", value: Some("name"), help: "the branch of the repository" },
            OptionSpec { name: "--registry", value: Some("name"), help: "the registry of `[registries]` that has it" },
            OptionSpec { name: "--crate", value: None, help: "add a crate of Rust" },
        ],
        max_arguments: usize::MAX,
        run: cmd::deps::add,
    },
    CommandSpec {
        name: "remove",
        usage: "<name>…",
        summary: "Remove packages from the project.",
        options: &[],
        max_arguments: usize::MAX,
        run: cmd::deps::remove,
    },
    CommandSpec {
        name: "update",
        usage: "[name…]",
        summary: "Choose the highest versions of the packages that rt.toml takes.",
        options: &[OptionSpec { name: "--precise", value: Some("version"), help: "the version of the package" }],
        max_arguments: usize::MAX,
        run: cmd::deps::update,
    },
    CommandSpec {
        name: "tree",
        usage: "",
        summary: "Print the packages that the project needs, or those of its workspace.",
        options: &[
            OptionSpec { name: "--depth", value: Some("n"), help: "how many levels to print" },
            OptionSpec { name: "--invert", value: Some("name"), help: "print what needs that package" },
            OptionSpec {
                name: "--modules",
                value: None,
                help: "print the packages of the workspace and their imports",
            },
            OptionSpec {
                name: "--layers",
                value: None,
                help: "with `--modules`, print the layers of each package too",
            },
            OptionSpec { name: "--format", value: Some("text|dot|json"), help: "how to print the modules" },
        ],
        max_arguments: 0,
        run: cmd::tree::run,
    },
    CommandSpec {
        name: "outdated",
        usage: "",
        summary: "List the packages that have newer versions.",
        options: &[JSON],
        max_arguments: 0,
        run: cmd::deps::outdated,
    },
    CommandSpec {
        name: "audit",
        usage: "",
        summary: "Look for known problems in the versions of the packages.",
        options: &[
            JSON,
            OptionSpec {
                name: "--deny",
                value: Some("low|medium|high|critical"),
                help: "fail from this severity up, instead of `high`",
            },
            OptionSpec {
                name: "--provenance",
                value: None,
                help: "say instead where each package was built, when it is known",
            },
        ],
        max_arguments: 0,
        run: cmd::deps::audit,
    },
    CommandSpec {
        name: "vendor",
        usage: "[dir]",
        summary: "Copy the packages to a folder of the project, and build from there.",
        options: &[],
        max_arguments: 1,
        run: cmd::deps::vendor,
    },
    CommandSpec {
        name: "publish",
        usage: "",
        summary: "Publish the package in a registry.",
        options: &[
            MEMBER,
            REGISTRY,
            OptionSpec { name: "--dry-run", value: None, help: "make the archive, print its files, and stop" },
        ],
        max_arguments: 0,
        run: cmd::publish::publish,
    },
    CommandSpec {
        name: "unpack",
        usage: "<archive>",
        summary: "Check the archive of a package and print what its manifest says.",
        options: &[OptionSpec { name: "--out", value: Some("dir"), help: "write its files in that new folder" }],
        max_arguments: 1,
        run: cmd::unpack::run,
    },
    CommandSpec {
        name: "yank",
        usage: "<name>@<version>",
        summary: "Withdraw a published version, so that nobody new chooses it.",
        options: &[REGISTRY, OptionSpec { name: "--undo", value: None, help: "bring the version back" }],
        max_arguments: 1,
        run: cmd::publish::yank,
    },
    CommandSpec {
        name: "login",
        usage: "",
        summary: "Log in to a registry with a browser.",
        options: &[REGISTRY],
        max_arguments: 0,
        run: cmd::login::login,
    },
    CommandSpec {
        name: "logout",
        usage: "",
        summary: "Cancel the token of a registry and forget it.",
        options: &[REGISTRY],
        max_arguments: 0,
        run: cmd::login::logout,
    },
    CommandSpec {
        name: "font",
        usage: "add <family>",
        summary: "Download a font with an open license into `assets/fonts`.",
        options: &[
            OptionSpec { name: "--weights", value: Some("400,700"), help: "its weights, instead of 400" },
            OptionSpec { name: "--subsets", value: Some("latin,greek"), help: "its subsets, instead of `latin`" },
        ],
        max_arguments: 2,
        run: cmd::font::run,
    },
    CommandSpec {
        name: "module",
        usage: "new <name>",
        summary: "Create a package of the workspace.",
        options: &[
            OptionSpec { name: "--template", value: Some("hexagonal|plain"), help: "what the package starts with" },
            OptionSpec { name: "--into", value: Some("dir"), help: "the folder of the package, instead of `modules`" },
        ],
        max_arguments: 2,
        run: cmd::module::run,
    },
    CommandSpec {
        name: "jobs",
        usage: "list | run <name> | history <name>",
        summary: "List the scheduled jobs, run one now or show its last runs.",
        options: &[JSON],
        max_arguments: 2,
        run: cmd::jobs::run,
    },
    CommandSpec {
        name: "test",
        usage: "[paths…]",
        summary: "Run the tests of the project.",
        options: TEST,
        max_arguments: usize::MAX,
        run: cmd::test::run,
    },
    CommandSpec {
        name: "bench",
        usage: "[paths…]",
        summary: "Measure the benchmarks of the project and compare them with the last run.",
        options: BENCH,
        max_arguments: usize::MAX,
        run: cmd::bench::run,
    },
    CommandSpec {
        name: "doc",
        usage: "",
        summary: "Write the documentation of the public API of the project.",
        options: DOC,
        max_arguments: 0,
        run: cmd::doc::run,
    },
    CommandSpec {
        name: "sql",
        usage: "prepare | schema | diff <name> | new <name>",
        summary: "Check the queries against the database, and write its types and its migrations.",
        options: &[
            OptionSpec { name: "--database", value: Some("url"), help: "the database, instead of that of `rt.toml`" },
            OptionSpec { name: "--check", value: None, help: "with `prepare`, say whether the records are current" },
            OptionSpec { name: "--out", value: Some("file"), help: "with `schema`, the file to write" },
        ],
        max_arguments: 2,
        run: cmd::sql::run,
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
        name: "dev",
        usage: "[-- args…]",
        summary: "Run the project, and build and start it again after each change.",
        options: &[
            OptionSpec { name: "--port", value: Some("n"), help: "the port, in place of `server.port`" },
            OptionSpec { name: "--host", value: Some("h"), help: "the address to listen on, also for other machines" },
            OptionSpec { name: "--cores", value: Some("n"), help: "how many cores the program uses" },
            OptionSpec { name: "--open", value: None, help: "open the page in the browser" },
            OptionSpec { name: "--no-reload", value: None, help: "leave the pages of the browser as they are" },
            OptionSpec { name: "--inspect", value: None, help: "wait for gdb before the program starts" },
        ],
        max_arguments: 0,
        run: cmd::dev::run,
    },
    CommandSpec {
        name: "fix",
        usage: "[paths…]",
        summary: "Make the rewrites that the diagnostics of the project propose.",
        options: &[MEMBER, WORKSPACE],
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
            MEMBER,
            WORKSPACE,
            AFFECTED,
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
            MEMBER,
            WORKSPACE,
            AFFECTED,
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
        options: &[JSON],
        max_arguments: 0,
        run: cmd::info::run,
    },
    CommandSpec {
        name: "tls",
        usage: "status",
        summary: "Print the certificate of the server: its domains, its end and its last renewal.",
        options: &[
            JSON,
            OptionSpec {
                name: "--cert",
                value: Some("path"),
                help: "the certificate, in place of that of the project",
            },
            OptionSpec { name: "--storage", value: Some("path"), help: "the folder where the server keeps it" },
        ],
        max_arguments: 1,
        run: cmd::tls::run,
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
        name: "upgrade",
        usage: "",
        summary: "Change to another version of rt.",
        options: &[
            OptionSpec { name: "--version", value: Some("version"), help: "the version, instead of the last one" },
            OptionSpec { name: "--channel", value: Some("stable|nightly"), help: "where the last one is looked for" },
            OptionSpec { name: "--rollback", value: None, help: "go back to the version that was in use before" },
            OptionSpec { name: "--reinstall", value: None, help: "download the files of the version in use again" },
        ],
        max_arguments: 0,
        run: cmd::upgrade::run,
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
