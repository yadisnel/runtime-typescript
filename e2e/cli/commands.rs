//! Every command of `rt` as a person uses it in a new project: its options, its output and its exit code.

#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::LazyLock;

use rt_e2e::toolchain::{Toolchain, copy_folder, root};

/// The exit codes that a person sees here.
const DONE: i32 = 0;
const FAILED: i32 = 1;
const USAGE: i32 = 2;
const ENVIRONMENT: i32 = 3;
const CONFIGURATION: i32 = 78;

/// What a person writes after `rt`, the exit code, and a text that the output has.
type Step = (&'static str, i32, &'static str);

/// The commands that work with no project.
const ANYWHERE: &[Step] = &[
    ("help", DONE, "Usage: rt <command> [options]"),
    ("help build", DONE, "--split-debuginfo"),
    ("build --help", DONE, "Usage: rt build"),
    ("help nothing", USAGE, "no command `nothing`"),
    ("nothing", USAGE, "no command `nothing`"),
    ("check --nothing", USAGE, "See `rt help check`"),
    ("--version", DONE, "rt "),
    ("version", DONE, "rt "),
    ("info", DONE, "ABI"),
    ("info --json", DONE, "{"),
    ("completions bash", DONE, "complete"),
    ("completions zsh", DONE, "compdef"),
    ("completions fish", DONE, "complete"),
    ("completions tcsh", USAGE, "bash, zsh, fish"),
    ("explain type::not-assignable", DONE, "ts wrong"),
    ("explain --list", DONE, "type::not-assignable"),
    ("explain nothing::here", USAGE, "nothing::here"),
    ("explain --from express.Router", DONE, "routes"),
    ("rtx list", DONE, ""),
    ("check", CONFIGURATION, "rt.toml"),
    ("build", CONFIGURATION, "rt.toml"),
    ("test", CONFIGURATION, "rt.toml"),
    ("new Wrong!", USAGE, "Wrong!"),
    ("run hello.ts -- a b", DONE, "a b"),
    ("run missing.ts", USAGE, "missing.ts"),
    ("unpack missing.rtpkg", ENVIRONMENT, "cannot read `missing.rtpkg`"),
];

/// The commands in a project with nothing wrong, one after another.
const PROJECT: &[Step] = &[
    ("init", DONE, ""),
    ("check", DONE, ""),
    ("check --deny-warnings --format json", DONE, ""),
    ("check --graph", DONE, "src/main.ts"),
    ("check --boundaries", DONE, ""),
    ("check --security", DONE, ""),
    ("fmt --check", DONE, ""),
    ("lint --deny-warnings", DONE, ""),
    ("fix", DONE, ""),
    ("test", DONE, "2 passed"),
    ("test --filter greets --json", DONE, "greets"),
    ("test --release", DONE, "2 passed"),
    ("bench", FAILED, "bench"),
    ("build", DONE, "dist/site"),
    ("build", DONE, "up to date"),
    ("build --emit ir", DONE, ".rt/ir"),
    ("build --timings --out other", DONE, "other/site"),
    ("build --target windows-x64", USAGE, "windows-x64"),
    ("doc", FAILED, "nothing to document"),
    ("tls status", FAILED, "no table `[tls]`"),
    ("unpack rt.toml", FAILED, "wrong archive"),
    ("tree", DONE, "site"),
    ("info", DONE, "site"),
    ("agents update", DONE, "nothing to update"),
    ("clean", DONE, ""),
];

/// The commands in a project with a file that has a wrong type, bad style and a mistake that is not an error.
const BROKEN: &[Step] = &[
    ("check", FAILED, "type::not-assignable"),
    ("check --format json", FAILED, "\"type::not-assignable\""),
    ("check --format sarif", FAILED, "\"2.1.0\""),
    ("build", FAILED, "type::not-assignable"),
    ("test", FAILED, "type::not-assignable"),
    ("fmt --check", FAILED, "src/main.ts"),
    ("fmt", DONE, ""),
    ("fmt --check", DONE, ""),
];

/// The commands that convert a project of Express, which has two mistakes that a person mends.
const CONVERTED: &[Step] = &[
    ("migrate shop --from nothing", USAGE, "express, next"),
    ("migrate shop --from express", DONE, "converted "),
    ("check -C shop-rt", FAILED, "habit::express-app"),
];

/// The commands whose tests are in another file: those of packages and of modules need a registry or a workspace, a
/// server of an editor or of an agent speaks a protocol, and the rest needs a database, a debugger, a browser or a
/// release.
const ELSEWHERE: &[&str] = &[
    "add", "remove", "update", "outdated", "audit", "vendor", "publish", "yank", "login", "logout", "font", "module",
    "sql", "debug", "lsp", "mcp", "doctor", "upgrade", "dev", "jobs",
];

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))));

/// An empty folder with this name.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("commands").join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the last run");
    }
    fs::create_dir_all(&folder).expect("a folder");
    folder
}

fn rt(folder: &Path, line: &str) -> Output {
    TOOLCHAIN.rt().args(line.split_whitespace()).current_dir(folder).output().expect("rt runs")
}

/// Runs each step in `folder`, and says all that is not as it should be.
fn follow(folder: &Path, steps: &[Step]) {
    let mut wrong = Vec::new();
    for (line, code, shown) in steps {
        let output = rt(folder, line);
        let text = [&output.stdout, &output.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned()).concat();
        if output.status.code() != Some(*code) || !text.contains(shown) {
            wrong.push(format!("rt {line}: {}, and not {code} with `{shown}`\n{text}", output.status));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A new project with the name `site`.
fn project(name: &str) -> PathBuf {
    let folder = folder(name);
    follow(&folder, &[("new site --no-git", DONE, "site")]);
    folder.join("site")
}

#[test]
fn the_commands_work_with_no_project() {
    let folder = folder("anywhere");
    fs::write(folder.join("hello.ts"), "import { args } from \"rt:cli\";\n\nconsole.log(args().join(\" \"));\n")
        .expect("a script");
    follow(&folder, ANYWHERE);
}

#[test]
fn a_project_goes_through_every_command() {
    follow(&project("project"), PROJECT);
}

#[test]
fn a_project_with_errors_fails_and_says_where() {
    let project = project("broken");
    let main = project.join("src/main.ts");
    let text = fs::read_to_string(&main).expect("the program");
    fs::write(&main, format!("const count:number='one'\nconsole.log(count);\n{text}")).expect("a wrong program");
    follow(&project, BROKEN);
}

#[test]
fn a_project_of_another_framework_is_converted() {
    let folder = folder("converted");
    copy_folder(&root().join("crates/rt-migrate/tests/express/shop"), &folder.join("shop"));
    follow(&folder, CONVERTED);
}

#[test]
fn every_command_of_the_help_has_a_test() {
    let help = String::from_utf8(rt(&folder("help"), "help").stdout).expect("a text");
    let commands = help.lines().skip_while(|line| *line != "Commands:").skip(1).take_while(|line| !line.is_empty());
    let listed: BTreeSet<&str> = commands.filter_map(|line| line.split_whitespace().next()).collect();
    let steps = [ANYWHERE, PROJECT, BROKEN, CONVERTED].concat();
    let tested = steps.iter().filter_map(|(line, _, _)| line.split_whitespace().next());
    let tested: BTreeSet<&str> = tested.chain(ELSEWHERE.iter().copied()).filter(|name| listed.contains(name)).collect();
    let missing: Vec<&&str> = listed.difference(&tested).collect();
    assert!(!listed.is_empty() && missing.is_empty(), "no test runs {missing:?}");
}

#[test]
fn a_toolchain_without_the_target_says_what_is_missing() {
    let project = project("target");
    let other = if cfg!(target_arch = "x86_64") { "linux-arm64" } else { "linux-x64" };
    // The toolchain that all the tests use has the targets that any of them added.
    let place = folder("bare");
    let toolchain = TOOLCHAIN.copied(&place);
    let part = place.join(format!("lib/rt/{other}-musl"));
    if part.exists() {
        fs::remove_dir_all(&part).expect("the runtime of the other target");
    }
    let output = toolchain.rt().args(["build", "--target", other]).current_dir(&project).output().expect("rt");
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(FAILED), "{text}");
    assert!(text.contains("build::target-missing"), "{text}");
}
