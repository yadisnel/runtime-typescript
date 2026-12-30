//! Library of `cargo xtask`, so each gate can be tested without a process.

#![forbid(unsafe_code)]

pub mod advisory;
pub mod agent_eval;
pub mod api_diff;
pub mod audit;
pub mod check_deps;
pub mod check_pinned;
pub mod check_rtx;
pub mod ci;
pub mod coverage;
pub mod differential;
pub mod e2e_coverage;
pub mod engine_compare;
pub mod fuzz;
pub mod gates;
pub mod import;
pub mod json;
mod judge;
pub mod libfuzzer;
pub mod manifest;
pub mod origin;
pub mod origin_doc;
pub mod release;
pub mod roots;
pub mod sha256;
pub mod sign;
pub mod strict_suite;
pub mod suites;
pub mod temp;
pub mod test262;
pub mod test_runner;
pub mod toolchain;
pub mod tsc_agree;
pub mod vsix;
pub mod workflows;
pub mod wpt;

use std::path::{Path, PathBuf};

use gates::{Shell, System};

/// Help text printed on a usage error.
pub const USAGE: &str = "usage: cargo xtask <command>\n\ncommands: ci, fmt, lint, check-deps, test, coverage, miri, \
fuzz, origin, import, specs, strict-suite, differential, bench-reference, tsc-agree, test262, wpt, check-workflows, check-pinned, check-rtx,
api-diff [<tag>], agent-eval, e2e-coverage, roots [--check | <csv>], vsix, toolchain --version <v> --host linux-x64|linux-arm64, \
release --version <v>, release-key <name> <first day> <last day>, advisory <file.json>";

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
    "engine-compare",
    "origin",
    "import",
    "specs",
    "strict-suite",
    "differential",
    "bench-reference",
    "tsc-agree",
    "test262",
    "wpt",
    "check-workflows",
    "check-pinned",
    "check-rtx",
    "api-diff",
    "agent-eval",
    "e2e-coverage",
    "roots",
    "vsix",
    "toolchain",
    "release",
    "release-key",
    "advisory",
];

/// Turns any error into a message with its context: `ctx(fs::read(p), "origin")` fails with `origin: <error>`.
///
/// # Errors
///
/// The error of `result` with `what` in front.
pub fn ctx<T, E: std::fmt::Display>(result: Result<T, E>, what: impl std::fmt::Display) -> Result<T, String> {
    match result {
        Ok(value) => Ok(value),
        Err(error) => Err(format!("{what}: {error}")),
    }
}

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
        "fmt" => steps(ctx(gates::fmt(root), "fmt").map_err(Error::Failed)?, shell),
        "lint" => steps(ctx(gates::lint(root), "lint").map_err(Error::Failed)?, shell),
        "test" => run_tests(root, shell, rest),
        "miri" => run_miri(root, shell),
        "specs" => steps(gates::specs(root), shell),
        "check-deps" => run_check_deps(root),
        "api-diff" => report("api-diff", api_diff::check(root, rest.first().map(String::as_str))),
        "e2e-coverage" => report("e2e-coverage", e2e_coverage::check(root)),
        "agent-eval" => run_agent_eval(root, rest),
        "check-rtx" => report("check-rtx", check_rtx::check(root, env!("CARGO_PKG_VERSION"))),
        "vsix" => {
            println!("{}", vsix::pack(root, env!("CARGO_PKG_VERSION")).map_err(Error::Failed)?.display());
            Ok(())
        }
        "toolchain" => run_toolchain(root, shell, rest),
        "release" => run_release(root, rest),
        "release-key" => run_release_key(rest),
        "advisory" => run_advisory(rest),
        "check-pinned" => report("check-pinned", check_pinned::check(root)),
        "check-workflows" => {
            report("check-workflows", workflows::unpinned(root))?;
            steps(workflows::steps(root).map_err(Error::Failed)?, shell)
        }
        "origin" => run_origin(root, rest),
        "roots" => run_roots(root, rest),
        "import" => run_import(root, rest),
        "ci" => run_ci(root, shell, rest),
        "coverage" => run_coverage(root, rest),
        "fuzz" => run_fuzz(root, rest),
        "engine-compare" => run_engine_compare(root, rest),
        "strict-suite" => run_strict_suite(root, shell, rest),
        "tsc-agree" => run_tsc_agree(root, rest),
        "differential" => run_differential(root, rest),
        "test262" => run_test262(root, rest),
        "wpt" => run_wpt(root, rest),
        name => run_suite_or_pending(root, shell, name),
    }
}

/// `engine-compare [--upstream <checkout>]` stages the engine of `Upstream` and compares, inside Linux on another host;
/// `engine-compare --stage-only` stages without comparing, and `engine-compare --staged` compares the engine already
/// staged (002 T032, T033).
fn run_engine_compare(root: &Path, args: &[String]) -> Result<(), Error> {
    let usage = || Error::Usage("engine-compare takes [--upstream <checkout>] [--stage-only], or --staged".to_owned());
    let (mut upstream, mut stage_only) = (root.join("../upstream/upstream"), false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--staged" if args.len() == 1 => {
                return engine_compare::run(root, &root.join(engine_compare::STAGE_DIR)).map_err(Error::Failed);
            }
            "--stage-only" => stage_only = true,
            "--upstream" => upstream = PathBuf::from(rest.next().ok_or_else(usage)?),
            _ => return Err(usage()),
        }
    }
    let stage = engine_compare::stage(root, &upstream).map_err(Error::Failed)?;
    if stage_only {
        println!(
            "engine-compare: the engine of Upstream at {} is in {}",
            engine_compare::UPSTREAM_COMMIT,
            stage.display()
        );
        return Ok(());
    }
    if cfg!(target_os = "linux") {
        return engine_compare::run(root, &stage).map_err(Error::Failed);
    }
    in_linux(root, &["engine-compare".to_owned(), "--staged".to_owned()])
}

/// `toolchain --version <v> --host <target>` (058): the archive of a version for a host, built inside the pinned image.
fn run_toolchain(root: &Path, shell: &mut dyn Shell, args: &[String]) -> Result<(), Error> {
    let usage = || Error::Usage("toolchain takes --version <v> and --host linux-x64 or linux-arm64".to_owned());
    let (version, host) = match args {
        [one, version, two, host] if one == "--version" && two == "--host" => (version, host),
        [one, host, two, version] if one == "--host" && two == "--version" => (version, host),
        _ => return Err(usage()),
    };
    let host = rt_names::Target::from_name(host).ok_or_else(usage)?;
    is_this_version(version)?;
    if !cfg!(target_os = "linux") {
        let command = ["toolchain", "--version", version, "--host", host.name].map(str::to_owned);
        return in_linux(root, &command);
    }
    let said = |program: &str, arguments: &[&str]| output(root, program, arguments).map_err(Error::Failed);
    let llvm = std::env::var_os(toolchain::LLVM).map(PathBuf::from);
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cargo")));
    let git = |arguments: &[&str]| said("git", &[&["-c", "safe.directory=*"], arguments].concat());
    let is_clean = git(&["status", "--porcelain"])?.is_empty();
    let place = toolchain::Place {
        root: root.to_path_buf(),
        target: root.join("target/toolchain"),
        sysroot: PathBuf::from(said("rustc", &["--print", "sysroot"])?),
        cargo_home: home.ok_or_else(|| Error::Failed("there is no HOME".to_owned()))?,
        llvm: llvm.unwrap_or_else(|| root.join("target/llvm").join(host.name)),
        commit: if is_clean { Some(git(&["rev-parse", "HEAD"])?) } else { None },
    };
    // Of the commit, so that another build of it gives the same manifest.
    let date = git(&["log", "-1", "--format=%cs"])?;
    let folder = root.join(toolchain::FOLDER).join(host.name);
    let path = toolchain::build(shell, &place, &folder, (version, &date), host).map_err(Error::Failed)?;
    println!("{}", path.display());
    Ok(())
}

/// Fails when a version that was asked for is not the one of the workspace.
fn is_this_version(version: &str) -> Result<(), Error> {
    let own = env!("CARGO_PKG_VERSION");
    if version == own {
        Ok(())
    } else {
        Err(Error::Failed(format!("the workspace has the version {own}, not {version}")))
    }
}

/// What a program writes, without the end of its line.
fn output(root: &Path, program: &str, arguments: &[&str]) -> Result<String, String> {
    let output = ctx(std::process::Command::new(program).args(arguments).current_dir(root).output(), program)?;
    if !output.status.success() {
        return Err(format!("`{program} {}`: {}", arguments.join(" "), String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Where the key of the releases is, from the variable that names it.
fn vault() -> Result<sign::Vault, Error> {
    let path = std::env::var(sign::PATH_VARIABLE);
    let missing = |_| Error::Failed(format!("`{}` has to say the path of the key in Vault", sign::PATH_VARIABLE));
    Ok(sign::Vault { program: "vault".to_owned(), path: path.map_err(missing)? })
}

/// `release --version <v>` (058 FR-006): the archives of the two hosts, signed and published if the owner says so.
fn run_release(root: &Path, args: &[String]) -> Result<(), Error> {
    let [option, version] = args else { return Err(Error::Usage("release takes --version <v>".to_owned())) };
    if option != "--version" {
        return Err(Error::Usage("release takes --version <v>".to_owned()));
    }
    is_this_version(version)?;
    let vault = vault()?;
    let keys = rt_pkg::release::keys().map_err(Error::Failed)?;
    let git = |arguments: &[&str]| output(root, "git", arguments).map_err(Error::Failed);
    if !git(&["status", "--porcelain"])?.is_empty() {
        return Err(Error::Failed("a release is made from a commit, and there are changes without one".to_owned()));
    }
    let commit = git(&["rev-parse", "HEAD"])?;
    for host in rt_names::TARGETS {
        let own =
            ["--target", host.name, "--", "cargo", "xtask", "toolchain", "--version", version, "--host", host.name];
        let step = gates::Step::new("scripts/test-linux.sh", &own, root);
        gates::run_all(&mut System, &[step]).map_err(Error::Failed)?;
    }
    let folder = root.join(toolchain::FOLDER);
    let plan = release::Plan { root, folder: &folder, version, commit: &commit, keys: &keys };
    let files = release::prepare(&plan, &vault).map_err(Error::Failed)?;
    let mut publisher = release::Publisher { program: "gh".to_owned(), ask: &mut ask };
    release::publish(&plan, &files, &mut publisher).map_err(Error::Failed)
}

/// `advisory <file.json>` (056 FR-008): a problem of rt itself, for everybody.
fn run_advisory(args: &[String]) -> Result<(), Error> {
    let [file] = args else { return Err(Error::Usage("advisory takes the file of an advisory".to_owned())) };
    let text = ctx(std::fs::read_to_string(file), file).map_err(Error::Failed)?;
    let written = advisory::Advisory::read(&text).map_err(|why| Error::Failed(format!("{file}: {why}")))?;
    let mut publisher = release::Publisher { program: "gh".to_owned(), ask: &mut ask };
    let form = advisory::publish(&written, &mut publisher).map_err(Error::Failed)?;
    print!("{form}");
    Ok(())
}

/// Asks the person at the terminal. Without a terminal nobody has answered.
fn ask(question: &str) -> Result<String, String> {
    use std::io::{BufRead as _, IsTerminal as _};
    if !std::io::stdin().is_terminal() {
        return Err("only a person at a terminal publishes".to_owned());
    }
    eprint!("{question}");
    let mut line = String::new();
    ctx(std::io::stdin().lock().read_line(&mut line), "the answer")?;
    Ok(line)
}

/// `release-key <name> <first day> <last day>` (058 FR-004): a new key, whose seed goes to Vault.
fn run_release_key(args: &[String]) -> Result<(), Error> {
    let [name, from, until] = args else {
        return Err(Error::Usage("release-key takes a name, a first day and a last day".to_owned()));
    };
    let line = sign::create(&vault()?, name, (from, until)).map_err(Error::Failed)?;
    println!("add this line to crates/rt-pkg/release-keys.txt:\n{line}");
    Ok(())
}

/// Runs `cargo xtask <command>` inside Linux with `scripts/test-linux.sh`, for the commands that need Linux programs.
fn in_linux(root: &Path, command: &[String]) -> Result<(), Error> {
    let status = std::process::Command::new("bash")
        .current_dir(root)
        .args(["scripts/test-linux.sh", "--", "cargo", "xtask"])
        .args(command)
        .status()
        .map_err(|e| Error::Failed(format!("scripts/test-linux.sh: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Failed(format!("`cargo xtask {}` in Linux failed", command.join(" "))))
    }
}

/// `strict-suite [--suite strict|lang] [--release] [--row <row>] [--code <code>]` (003 FR-027): "no suite yet" until 003 creates the suite
/// folder (001 FR-020), then the runner with the compiler of `RT_COMPILER` (`target/debug/rt` by default) and the
/// official compiler of `RT_TSC` (the pinned TypeScript by default); `--record` writes the expected outputs with that
/// compiler and the Node.js of `RT_NODE` (the pinned one by default).
fn run_strict_suite(root: &Path, shell: &mut dyn Shell, args: &[String]) -> Result<(), Error> {
    let options = strict_suite::options(args).map_err(Error::Usage)?;
    if let Some(suites::Plan::NoSuiteYet(_)) = suites::plan(root, "strict-suite") {
        return run_suite_or_pending(root, shell, "strict-suite");
    }
    // The pinned tools and rt are Linux programs: on another host the suite runs inside Linux, but for a record with
    // tools of that host.
    let is_native = options.record && ["RT_TSC", "RT_NODE"].iter().all(|tool| std::env::var_os(tool).is_some());
    if !cfg!(target_os = "linux") && !is_native {
        let mut command = vec!["strict-suite".to_owned()];
        command.extend(args.iter().cloned());
        return in_linux(root, &command);
    }
    let tool = |var: &str, pinned: fn(&Path) -> Result<PathBuf, String>| match std::env::var_os(var) {
        Some(exe) => Ok(PathBuf::from(exe)),
        None => pinned(root),
    };
    let rt = compiler(root, !options.record)?;
    let tsc = tool("RT_TSC", strict_suite::pinned_tsc).map_err(Error::Failed)?;
    let node = || tool("RT_NODE", strict_suite::pinned_node);
    let suite = root.join("crates/rtc-tests").join(options.suite.as_deref().unwrap_or("strict"));
    let report = strict_suite::command(&suite, &options, &rt, &tsc, &node);
    match report {
        Ok(text) => {
            print!("{text}");
            Ok(())
        }
        Err(text) => Err(Error::Failed(text)),
    }
}

/// The compiler that the suites run: the one of `RT_COMPILER`, or `target/debug/rt`, which is built from the code of the
/// workspace when it `is_run`.
fn compiler(root: &Path, is_run: bool) -> Result<PathBuf, Error> {
    if let Some(own) = std::env::var_os("RT_COMPILER") {
        return Ok(own.into());
    }
    if is_run && root.join("crates/rt-cli").is_dir() {
        let mut cargo = std::process::Command::new("cargo");
        let status = cargo.args(["build", "-q", "-p", "rt-cli"]).current_dir(root).status();
        if !ctx(status, "cargo build -p rt-cli").map_err(Error::Failed)?.success() {
            return Err(Error::Failed("the compiler does not build".to_owned()));
        }
    }
    Ok(root.join("target/debug/rt"))
}

/// `differential` (020): runs the corpora, or the programs it generates, with the compiler of `RT_COMPILER`
/// (`target/debug/rt` by default), the official compiler of `RT_TSC` and the reference engine of `RT_NODE`, the pinned
/// ones by default. What `rt` builds runs in Linux only, so another host runs the command there.
fn run_differential(root: &Path, args: &[String]) -> Result<(), Error> {
    let options = differential::options(args).map_err(Error::Usage)?;
    if !root.join(differential::FOLDER).is_dir() {
        println!("differential: no suite yet (020 adds it in `{}`)", differential::FOLDER);
        return Ok(());
    }
    let named = |variable: &str| std::env::var_os(variable).map(PathBuf::from);
    let (rt, tsc, node) = (named("RT_COMPILER"), named("RT_TSC"), named("RT_NODE"));
    if !cfg!(target_os = "linux") && (rt.is_none() || tsc.is_none() || node.is_none()) {
        let mut command = vec!["differential".to_owned()];
        command.extend(args.iter().cloned());
        return in_linux(root, &command);
    }
    let tools = differential::Tools {
        rt: compiler(root, true)?,
        tsc: tsc.map_or_else(|| strict_suite::pinned_tsc(root), Ok).map_err(Error::Failed)?,
        node: node.map_or_else(|| strict_suite::pinned_node(root), Ok).map_err(Error::Failed)?,
    };
    let limit = std::env::var("RT_WORKERS").ok();
    let cores = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let report = differential::command(root, &options, tools, tsc_agree::workers(limit.as_deref(), cores));
    print!("{}", report.map_err(Error::Failed)?);
    Ok(())
}

/// `test262 [--release] [--filter <text>]` (019 FR-002): builds the selected tests with the compiler of `RT_COMPILER`
/// (`target/debug/rt` by default) and runs them, inside Linux on another host. `--select` chooses them again with the
/// official compiler of `RT_TSC` and the reference engine of `RT_NODE`, the pinned ones by default, which are programs
/// of Linux.
fn run_test262(root: &Path, args: &[String]) -> Result<(), Error> {
    let options = test262::options("test262", args).map_err(Error::Usage)?;
    if !options.select && !root.join(test262::FOLDER).is_dir() {
        println!("test262: no suite yet (019 adds it in `{}`)", test262::FOLDER);
        return Ok(());
    }
    run_conformance(root, args, "test262", test262::pinned, test262::write_selection, test262::command)
}

/// `wpt [--release] [--filter <text>]` (021 FR-001): the same with the Web Platform Tests.
fn run_wpt(root: &Path, args: &[String]) -> Result<(), Error> {
    run_conformance(root, args, "wpt", wpt::pinned, wpt::write_selection, wpt::command)
}

/// Chooses the tests of the suite `name`.
type Select = fn(&Path, &Path, &test262::Tools, usize) -> Result<String, String>;
/// Builds and runs the tests chosen.
type RunTests =
    fn(&Path, &Path, &test262::Options, &(dyn strict_suite::Compiler + Sync), usize) -> Result<String, String>;

fn run_conformance(
    root: &Path,
    args: &[String],
    name: &str,
    pinned: fn(&Path) -> Result<PathBuf, String>,
    select: Select,
    tests: RunTests,
) -> Result<(), Error> {
    let options = test262::options(name, args).map_err(Error::Usage)?;
    let (tsc, node) = (std::env::var_os("RT_TSC"), std::env::var_os("RT_NODE"));
    let is_native = options.select && tsc.is_some() && node.is_some();
    if !cfg!(target_os = "linux") && !is_native {
        let mut command = vec![name.to_owned()];
        command.extend(args.iter().cloned());
        return in_linux(root, &command);
    }
    let suite = pinned(root).map_err(Error::Failed)?;
    let threads = std::thread::available_parallelism().map_or(1, |cores| cores.get().div_ceil(2));
    let report = if options.select {
        let tsc = tsc.map_or_else(|| strict_suite::pinned_tsc(root), |exe| Ok(exe.into()));
        let node = node.map_or_else(|| strict_suite::pinned_node(root), |exe| Ok(exe.into()));
        let tools = test262::Tools { tsc: tsc.map_err(Error::Failed)?, node: node.map_err(Error::Failed)? };
        select(root, &suite, &tools, threads)
    } else {
        let rt = compiler(root, true)?;
        tests(root, &suite, &options, &strict_suite::RtCompiler { rt }, threads)
    };
    print!("{}", report.map_err(Error::Failed)?);
    Ok(())
}

/// `tsc-agree [--select | --case <name> | --match <text>… | --record <program>]` (007 FR-010, FR-011): with `--select`, selects the conformance tests of the
/// pinned official repository and writes `crates/rtc-types/conformance/selection.tsv`; otherwise runs rt's type
/// checker and the official compiler of `RT_TSC` (the pinned TypeScript by default) on the rt corpus and on the
/// selected conformance tests, or on the one case `--case` names or those whose name has one of the texts of
/// `--match`, judges both corpora and writes the findings of each disagreement to `target/xtask/tsc-agree.tsv`.
/// `--record` writes the `.expected` file of a program of the rt corpus (`m1/symbols`) with the official findings.
fn run_tsc_agree(root: &Path, args: &[String]) -> Result<(), Error> {
    let only = match args {
        [flag] if flag == "--select" => {
            let repo = tsc_agree::pinned_conformance(root).map_err(Error::Failed)?;
            let cases = tsc_agree::conformance_cases(&repo).map_err(Error::Failed)?;
            let out = root.join("crates/rtc-types/conformance/selection.tsv");
            let kept = tsc_agree::write_selection(&cases, &out).map_err(Error::Failed)?;
            println!("tsc-agree: {kept} of {} conformance tests kept in {}", cases.len(), out.display());
            return Ok(());
        }
        [] => Wanted::All,
        [flag, name] if flag == "--case" => Wanted::Case(name),
        [flag, name] if flag == "--record" => Wanted::Record(name),
        [flag, texts @ ..] if flag == "--match" && !texts.is_empty() => Wanted::Matching(texts),
        _ => {
            let usage = "tsc-agree takes --select, --case <name>, --match <text>…, --record <program>, or nothing";
            return Err(Error::Usage(usage.to_owned()));
        }
    };
    // The pinned compiler is a Linux program: elsewhere the check runs inside Linux, unless RT_TSC names another.
    let tsc = match std::env::var_os("RT_TSC") {
        Some(exe) => PathBuf::from(exe),
        None if cfg!(target_os = "linux") => strict_suite::pinned_tsc(root).map_err(Error::Failed)?,
        None => {
            let mut command = vec!["tsc-agree".to_owned()];
            command.extend(args.iter().cloned());
            return in_linux(root, &command);
        }
    };
    let tsc = tsc_agree::Tsc { exe: tsc };
    match only {
        Wanted::Record(name) => record_expected(root, &tsc, name),
        only => agreement(root, &tsc, &only),
    }
}

/// The cases a `tsc-agree` run looks at.
enum Wanted<'a> {
    /// Both corpora.
    All,
    /// The case of this name.
    Case(&'a str),
    /// The cases whose name has one of these texts.
    Matching(&'a [String]),
    /// The program of the rt corpus whose expected errors are written.
    Record(&'a str),
}

impl Wanted<'_> {
    fn takes(&self, name: &str) -> bool {
        match self {
            Wanted::All => true,
            Wanted::Case(only) | Wanted::Record(only) => *only == name,
            Wanted::Matching(texts) => texts.iter().any(|text| name.contains(text.as_str())),
        }
    }
}

/// Writes `crates/rtc-tests/types/<name>.expected` with the official findings on that program.
fn record_expected(root: &Path, tsc: &tsc_agree::Tsc, name: &str) -> Result<(), Error> {
    let corpus = root.join("crates/rtc-tests/types");
    let cases = tsc_agree::rt_cases(&corpus).map_err(Error::Failed)?;
    let case = cases
        .iter()
        .find(|case| case.name == name)
        .ok_or_else(|| Error::Failed(format!("tsc-agree: no program {name} in {}", corpus.display())))?;
    let work = temp::TempDir::new("tsc-record").map_err(Error::Failed)?;
    let text = tsc_agree::expected_text(case, &tsc.findings(case, &work).map_err(Error::Failed)?);
    let out = corpus.join(format!("{name}.expected"));
    ctx(std::fs::write(&out, &text), out.display().to_string()).map_err(Error::Failed)?;
    print!("{text}");
    Ok(())
}

/// The agreement of rt's checker with `tsc` on the cases of both corpora `only` takes.
fn agreement(root: &Path, tsc: &tsc_agree::Tsc, only: &Wanted<'_>) -> Result<(), Error> {
    let wanted = |name: &str| only.takes(name);
    let rt: Vec<tsc_agree::Case> = tsc_agree::rt_cases(&root.join("crates/rtc-tests/types"))
        .map_err(Error::Failed)?
        .into_iter()
        .filter(|case| wanted(&case.name))
        .collect();
    let conformance_dir = root.join("crates/rtc-types/conformance");
    let selection = std::fs::read_to_string(conformance_dir.join("selection.tsv")).unwrap_or_default();
    let kept: std::collections::BTreeSet<&str> =
        selection.lines().filter_map(|line| line.strip_suffix("\tkept")).collect();
    let repo = tsc_agree::pinned_conformance(root).map_err(Error::Failed)?;
    let conformance: Vec<tsc_agree::Case> = tsc_agree::conformance_cases(&repo)
        .map_err(Error::Failed)?
        .into_iter()
        .filter(|case| kept.contains(case.name.as_str()) && wanted(&case.name))
        .collect();
    let known_text = std::fs::read_to_string(conformance_dir.join("known-differences.md")).unwrap_or_default();
    let known = tsc_agree::known_differences(&known_text);
    let work = temp::TempDir::new("tsc-agree").map_err(Error::Failed)?;
    let limit = std::env::var("RT_WORKERS").ok();
    let workers =
        tsc_agree::workers(limit.as_deref(), std::thread::available_parallelism().map_or(4, std::num::NonZero::get));
    let mut failed = Vec::new();
    let mut report_file = String::new();
    for (corpus, cases) in [(tsc_agree::Corpus::Rt, rt), (tsc_agree::Corpus::Conformance, conformance)] {
        let results =
            tsc_agree::comparisons(&cases, tsc, &work.join(format!("{corpus:?}")), workers).map_err(Error::Failed)?;
        report_file.push_str(&tsc_agree::report_tsv(&results));
        let results: Vec<(String, tsc_agree::Outcome)> = results.into_iter().map(|(n, c)| (n, c.outcome)).collect();
        match tsc_agree::evaluate(corpus, &results, &known) {
            Ok(report) => print!("{report}"),
            Err(report) => failed.push(report),
        }
    }
    // A run of a few cases shows their findings; a full one leaves them in the file.
    if !matches!(only, Wanted::All) {
        print!("{report_file}");
    }
    let out = root.join("target/xtask");
    ctx(
        std::fs::create_dir_all(&out).and_then(|()| std::fs::write(out.join("tsc-agree.tsv"), &report_file)),
        "tsc-agree",
    )
    .map_err(Error::Failed)?;
    if failed.is_empty() { Ok(()) } else { Err(Error::Failed(failed.concat())) }
}

fn run_tests(root: &Path, shell: &mut dyn Shell, args: &[String]) -> Result<(), Error> {
    let options = test_runner::options(args).map_err(Error::Usage)?;
    let home = match &options.backend {
        Some(backend) => Some(test_runner::backend_home(root, backend).map_err(Error::Failed)?),
        None => None,
    };
    test_runner::run(root, shell, &options.cargo_args, home.as_deref()).map_err(Error::Failed)
}

fn run_miri(root: &Path, shell: &mut dyn Shell) -> Result<(), Error> {
    let steps = gates::miri(root);
    if steps.is_empty() {
        println!("miri: no crate yet ({} arrive with 002, 010 and 011)", gates::MIRI_CRATES.join(", "));
    }
    gates::run_all(shell, &steps).map_err(Error::Failed)?;
    for target in fuzz::miri_targets(root).map_err(Error::Failed)? {
        fuzz::replay_miri(root, &target).map_err(Error::Failed)?;
    }
    Ok(())
}

fn run_fuzz(root: &Path, args: &[String]) -> Result<(), Error> {
    let usage = || Error::Usage("fuzz takes <target> | --all, then [--time <seconds>]".to_owned());
    let (which, seconds) = match args {
        [which] => (which, 60),
        [which, flag, time] if flag == "--time" => (which, time.parse::<u32>().map_err(|_| usage())?),
        _ => return Err(usage()),
    };
    let cache = root.join("target/fuzz/libfuzzer");
    let list = if which == "--all" { fuzz::targets(root).map_err(Error::Failed)? } else { vec![which.clone()] };
    if list.is_empty() {
        println!("fuzz: no targets yet (each parser's specification adds its own)");
    }
    for target in &list {
        fuzz::replay(root, target).map_err(Error::Failed)?;
        fuzz::run(root, &cache, target, seconds).map_err(Error::Failed)?;
    }
    Ok(())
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
    ctx(
        std::fs::create_dir_all(&report).and_then(|()| std::fs::write(report.join("ci.json"), ci::json(&outcomes))),
        "ci",
    )
    .map_err(Error::Failed)?;
    match outcomes.iter().find_map(|o| o.error.as_ref().map(|e| (o.name, e))) {
        Some((name, error)) => Err(Error::Failed(format!("ci: gate `{name}` failed: {error}"))),
        None => Ok(()),
    }
}

fn run_coverage(root: &Path, args: &[String]) -> Result<(), Error> {
    let usage = || Error::Usage("coverage takes --min <percent> [--unit <crate>]".to_owned());
    let (min, unit) = match args {
        [flag, min] if flag == "--min" => (min, None),
        [flag, min, unit_flag, unit] if flag == "--min" && unit_flag == "--unit" => (min, Some(unit.as_str())),
        _ => return Err(usage()),
    };
    let Ok(min) = min.parse::<f64>() else { return Err(usage()) };
    let summaries = coverage::run(root, min, unit).map_err(Error::Failed)?;
    println!("coverage: {} crates at or above {min} % (target/coverage/summary.json)", summaries.len());
    Ok(())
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
        [flag, dir] if flag == "--tree-hash" => {
            println!("{}", ctx(origin_doc::tree_sha256(&root.join(dir)), dir).map_err(Error::Failed)?);
            Ok(())
        }
        _ => Err(Error::Usage("origin takes --write, --check or --tree-hash <folder>".to_owned())),
    }
}

/// `cargo xtask roots [--check | <csv>]`: the table of `rt-roots` from the stored CCADB report or from a new one.
fn run_roots(root: &Path, args: &[String]) -> Result<(), Error> {
    let new = match args {
        [flag] if flag == "--check" => return report("roots", roots::check(root)),
        [] => None,
        [file] if !file.starts_with('-') => Some(Path::new(file)),
        _ => return Err(Error::Usage("roots takes --check or the CSV file of a new report".to_owned())),
    };
    let count = roots::write(root, new).map_err(Error::Failed)?;
    println!("roots: {count} roots in crates/rt-roots");
    Ok(())
}

/// `cargo xtask agent-eval`: an agent, or the solutions, on the tasks of `evals/tasks/`.
///
/// # Errors
///
/// [`Error::Usage`] for wrong arguments, [`Error::Failed`] when it cannot run or a solution is wrong.
fn run_agent_eval(root: &Path, args: &[String]) -> Result<(), Error> {
    let asked = agent_eval::asked(args).map_err(Error::Usage)?;
    let now = ctx(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH), "agent-eval");
    let name = now.map_err(Error::Failed)?.as_secs().to_string();
    print!("{}", agent_eval::run(root, &asked, &mut agent_eval::Local, &name).map_err(Error::Failed)?);
    Ok(())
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

fn report(gate: &str, result: Result<Vec<String>, String>) -> Result<(), Error> {
    let messages = result.map_err(Error::Failed)?;
    for message in &messages {
        eprintln!("{message}");
    }
    if messages.is_empty() {
        println!("{gate}: OK");
        Ok(())
    } else {
        Err(Error::Failed(format!("{gate}: {} findings", messages.len())))
    }
}

/// Root of the repository: the nearest folder with `rust-toolchain.toml`, from the current one up.
///
/// It is looked up when `xtask` runs, because the build cache shares this library between worktrees.
#[must_use]
pub fn repository_root() -> PathBuf {
    let current = std::env::current_dir().unwrap_or_default();
    root_above(&current).unwrap_or(&current).to_path_buf()
}

/// The nearest folder with `rust-toolchain.toml`, from `folder` up.
#[must_use]
pub fn root_above(folder: &Path) -> Option<&Path> {
    folder.ancestors().find(|folder| folder.join("rust-toolchain.toml").is_file())
}

/// Runs `check-deps` on `root`, printing one line per finding.
///
/// # Errors
///
/// [`Error::Failed`] with the number of findings, or with the I/O error that stopped the check.
pub fn run_check_deps(root: &Path) -> Result<(), Error> {
    let findings = ctx(check_deps::check(root), "check-deps").map_err(Error::Failed)?;
    for finding in &findings {
        eprintln!("{finding}");
    }
    let stale = origin::check(root).err();
    if let Some(message) = &stale {
        eprintln!("{message}");
    }
    if findings.is_empty() && stale.is_none() {
        println!("check-deps: OK");
        Ok(())
    } else {
        Err(Error::Failed(format!("check-deps: {} findings", findings.len() + usize::from(stale.is_some()))))
    }
}
