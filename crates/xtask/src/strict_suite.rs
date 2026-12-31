//! The runner of `cargo xtask strict-suite`. Every accepted program `accepted/<row>.ts` must
//! compile, exit with code 0 and print exactly its `<row>.out`; every rejected program `rejected/<name>.ts` must fail to
//! compile with exactly the diagnostic of its `<name>.expected`, and its `<name>.fixed.ts` (or `<name>.fixed/` for a
//! rewrite of several modules) must compile. A rejected program is named after its code without the `strict::` prefix,
//! or as `num-<name>` for one of the family `num::`. Each program states its milestone on its first line
//! (`// milestone: M1`); the programs of a milestone above the one in `MILESTONE`, which the compiler has reached, are
//! listed apart and not run, because they are written before the compiler supports them.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bounded;
use crate::temp::TempDir;

/// The code the rejected program `name` shows: `num::literal-range` for `num-literal-range`, and a code of the family
/// `strict::` for a name without a family.
#[must_use]
pub fn code_of(name: &str) -> String {
    name.strip_prefix("num-").map_or_else(|| format!("strict::{name}"), |rest| format!("num::{rest}"))
}

/// The file, in the suite folder, that names the milestone the compiler has reached.
pub const MILESTONE_FILE: &str = "MILESTONE";

/// Builds one program.
pub trait Compiler {
    /// Builds `source` into `out_dir` and returns the executable, or the diagnostics as the compiler printed them.
    ///
    /// # Errors
    ///
    /// The diagnostics of a program that does not compile.
    fn build(&self, source: &Path, out_dir: &Path, release: bool) -> Result<PathBuf, String>;
}

/// The name of each program's project, which its executable takes.
const PROJECT_NAME: &str = "strict";

/// The manifest of each program's project (`rt.toml`), with the locales that the programs of the suites use.
const PROJECT_MANIFEST: &str = "[package]\nname = \"strict\"\nversion = \"0.0.0\"\n\n[i18n]\n\
     locales = [\"en\", \"en-US\", \"es\", \"es-ES\", \"de-DE\", \"fr-FR\", \"ja-JP\"]\n";

/// Makes in `dir` a project whose `src/main.ts` is `source`, with the files of `rt new` (`rt_project::templates`); for a
/// row of several modules (`source` is `<row>/main.ts`) every module of the row goes to `src/`.
///
/// # Errors
///
/// A file that cannot be written.
pub fn make_project(dir: &Path, source: &Path) -> Result<PathBuf, String> {
    let project = dir.join("project");
    std::fs::create_dir_all(project.join("src")).map_err(at(&project))?;
    for (name, text) in rt_project::templates::NEW {
        std::fs::write(project.join(name), text).map_err(at(&project.join(name)))?;
    }
    std::fs::write(project.join("rt.toml"), PROJECT_MANIFEST).map_err(at(&project))?;
    let row = source.parent().filter(|_| source.file_name().is_some_and(|name| name == ROW_MAIN));
    match row {
        Some(row) => copy_folder(row, &project.join("src"))?,
        None => {
            std::fs::copy(source, project.join("src/main.ts")).map_err(at(source))?;
        }
    }
    Ok(project)
}

/// Copies the files of `from`, and those of its folders, to `to`.
fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(at(to))?;
    for entry in std::fs::read_dir(from).map_err(at(from))?.flatten() {
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_folder(&path, &target)?;
        } else {
            std::fs::copy(&path, &target).map_err(at(&path))?;
        }
    }
    Ok(())
}

/// Whether one of the files of `folder`, or of its folders, imports a module of the library of rt.
fn uses_library(folder: &Path) -> Result<bool, String> {
    for entry in std::fs::read_dir(folder).map_err(at(folder))?.flatten() {
        let path = entry.path();
        let is_found = if path.is_dir() {
            uses_library(&path)?
        } else {
            std::fs::read_to_string(&path).map_err(at(&path))?.contains(" from \"rt:")
        };
        if is_found {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Writes in `project` the declarations of `rt:*`, as `rt check` does, when the program imports one of its modules: the
/// official compiler has no other way to know them.
///
/// # Errors
///
/// A file that cannot be read or written.
pub fn declare_library(project: &Path) -> Result<(), String> {
    if !uses_library(&project.join("src"))? {
        return Ok(());
    }
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    rt_project::pool::deep(|| rt_project::types::write(project, &library, None)).map_err(at(project))
}

/// The compiler `rt`: each program becomes `src/main.ts` of a project made by [`make_project`], built with
/// `rt build --out`.
pub struct RtCompiler {
    /// The `rt` executable.
    pub rt: PathBuf,
}

impl Compiler for RtCompiler {
    fn build(&self, source: &Path, out_dir: &Path, release: bool) -> Result<PathBuf, String> {
        let project = make_project(out_dir, source)?;
        let bin = out_dir.join("bin");
        let mut command = Command::new(&self.rt);
        // The suites build several programs at once, and each thread of a release build has its part of the program.
        command.current_dir(&project).args(["build", "--jobs", "1", "--out"]).arg(&bin);
        if release {
            command.arg("--release");
        }
        let output = crate::ctx(bounded::output(&mut command), self.rt.display())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        // The lists of its licenses and of its parts are beside it.
        let program = bin.join(PROJECT_NAME);
        if program.is_file() {
            Ok(program)
        } else {
            Err(format!("`rt build` left no program at {}", program.display()))
        }
    }
}

/// The official TypeScript compiler, which must accept every accepted program and every rewrite with the project
/// configuration.
pub trait OfficialChecker {
    /// Type-checks `project`.
    ///
    /// # Errors
    ///
    /// The compiler's errors.
    fn check(&self, project: &Path) -> Result<(), String>;
}

/// The pinned TypeScript compiler (`typescript` of `scripts/fetch-pinned.sh`), run as `tsc -p <project> --noEmit`.
pub struct Tsc {
    /// The `tsc` executable.
    pub exe: PathBuf,
}

impl OfficialChecker for Tsc {
    fn check(&self, project: &Path) -> Result<(), String> {
        declare_library(project)?;
        let output = Command::new(&self.exe).arg("-p").arg(project).arg("--noEmit").output().map_err(at(&self.exe))?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
    }
}

/// The pinned `tsc` under `root/target/tools/`, downloaded and checked with `scripts/fetch-pinned.sh` the first time.
///
/// # Errors
///
/// A download, checksum or extraction that fails.
pub fn pinned_tsc(root: &Path) -> Result<PathBuf, String> {
    let dir = root.join("target/tools/typescript");
    let exe = dir.join("package/lib/tsc");
    if exe.is_file() {
        return Ok(exe);
    }
    let archive = fetch_pinned(root, "typescript", &dir)?;
    let untar = Command::new("tar").arg("-xzf").arg(&archive).arg("-C").arg(&dir).status();
    if !untar.map_err(cause("tar"))?.success() || !exe.is_file() {
        return Err(format!("{archive} has no package/lib/tsc"));
    }
    Ok(exe)
}

/// The reference engine: a program's expected output is what it prints when the official compiler emits it to
/// JavaScript and Node.js runs it.
pub trait Reference {
    /// The standard output of `project`, built and run in the work folder `work`.
    ///
    /// # Errors
    ///
    /// A program that does not emit, or that does not end with code 0.
    fn output(&self, project: &Path, work: &Path) -> Result<String, String>;
}

/// The Node.js resolve hook that maps a relative specifier without extension to `<p>.js` or `<p>/index.js`.
const RESOLVE_HOOK: &str = r#"import { registerHooks } from "node:module";
registerHooks({
  resolve(specifier, context, next) {
    if (/^\.{1,2}\//.test(specifier) && !/\.[cm]?js$/.test(specifier)) {
      try {
        return next(`${specifier}.js`, context);
      } catch {
        return next(`${specifier}/index.js`, context);
      }
    }
    return next(specifier, context);
  },
});
"#;

/// The pinned TypeScript compiler and Node.js.
pub struct NodeReference {
    /// The `tsc` executable.
    pub tsc: PathBuf,
    /// The `node` executable.
    pub node: PathBuf,
}

impl Reference for NodeReference {
    fn output(&self, project: &Path, work: &Path) -> Result<String, String> {
        let js = work.join("js");
        let emitted = Command::new(&self.tsc)
            .arg("-p")
            .arg(project)
            .args(["--noEmit", "false", "--outDir"])
            .arg(&js)
            .arg("--rootDir")
            .arg(project)
            .output()
            .map_err(at(&self.tsc))?;
        if !emitted.status.success() {
            return Err(format!("tsc: {}", String::from_utf8_lossy(&emitted.stdout)));
        }
        // The emitted modules are ES modules, and their relative specifiers have no extension, as rt resolves them:
        // a resolve hook gives Node.js the same rule.
        std::fs::write(js.join("package.json"), "{ \"type\": \"module\" }\n").map_err(at(&js.join("package.json")))?;
        let hook = work.join("resolve-extensionless.mjs");
        std::fs::write(&hook, RESOLVE_HOOK).map_err(at(&hook))?;
        // The zone that rt has without `TZ` (JD-012).
        let ran = Command::new(&self.node)
            .env("TZ", "UTC")
            .arg("--import")
            .arg(format!("file://{}", hook.display()))
            .arg(js.join("src/main.js"))
            .output()
            .map_err(at(&self.node))?;
        if !ran.status.success() {
            return Err(format!("node: {} {}", ran.status, String::from_utf8_lossy(&ran.stderr)));
        }
        Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
    }
}

/// Writes `<row>.out` for every accepted program of `suite` with `reference`, or `<row>.js.out` for a divergent one,
/// and returns the rows written. A program that imports a module of the library of rt keeps its `.out`, written by hand,
/// because the reference engine does not have the module.
///
/// # Errors
///
/// The first program the reference cannot run, and a file that cannot be written.
pub fn record(suite: &Path, reference: &dyn Reference) -> Result<Vec<String>, String> {
    let folder = suite.join("accepted");
    let mut rows = Vec::new();
    for row in &programs(&folder) {
        let dir = work_dir(&format!("{row}-record"))?;
        let project = make_project(&dir, &source_of(&folder, row))?;
        if uses_library(&project.join("src"))? {
            continue;
        }
        rows.push(row.clone());
        let output = reference.output(&project, &dir).map_err(|e| format!("{row}: {e}"))?;
        // A divergent row keeps the `.out` of rt, written by hand, and gets the engine's output apart.
        let extension = if divergence_of(&source_of(&folder, row)).is_some() { "js.out" } else { "out" };
        let out = folder.join(format!("{row}.{extension}"));
        std::fs::write(&out, output).map_err(at(&out))?;
    }
    Ok(rows)
}

/// The pinned `node` under `root/target/tools/`, downloaded and checked with `scripts/fetch-pinned.sh` the first time.
///
/// # Errors
///
/// A download, checksum or extraction that fails.
pub fn pinned_node(root: &Path) -> Result<PathBuf, String> {
    let dir = root.join("target/tools/node");
    if let Some(node) = find_node(&dir) {
        return Ok(node);
    }
    let archive = fetch_pinned(root, "node", &dir)?;
    let untar = Command::new("tar").arg("-xJf").arg(&archive).arg("-C").arg(&dir).status();
    if !untar.map_err(cause("tar"))?.success() {
        return Err(format!("{archive} could not be extracted"));
    }
    find_node(&dir).ok_or(format!("{archive} has no bin/node"))
}

/// The engine that the tests run JavaScript with: the one of `RT_NODE`, or the pinned one, which is for Linux. Another
/// machine has its own.
///
/// # Errors
///
/// Those of [`pinned_node`].
pub fn node_of_tests(root: &Path) -> Result<PathBuf, String> {
    match std::env::var_os("RT_NODE") {
        Some(node) => Ok(PathBuf::from(node)),
        None if cfg!(target_os = "linux") => pinned_node(root),
        None => Ok(PathBuf::from("node")),
    }
}

/// The `bin/node` of the extracted release in `dir`.
fn find_node(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path().join("bin/node")).find(|node| node.is_file())
}

/// The pinned suite `name` under `root/target/tools/`, downloaded the first time: the folders and files `parts` of it, or all of
/// it if there are none.
///
/// # Errors
///
/// A download, checksum or extraction that fails.
pub fn extract_pinned(root: &Path, name: &str, parts: &[&str]) -> Result<PathBuf, String> {
    let dir = root.join("target/tools").join(name);
    let suite = dir.join("suite");
    if suite.is_dir() {
        return Ok(suite);
    }
    let archive = fetch_pinned(root, name, &dir)?;
    let unread = || format!("{archive} could not be extracted");
    let listed = Command::new("tar").arg("-tzf").arg(&archive).output().map_err(cause("tar"))?;
    let listed = String::from_utf8_lossy(&listed.stdout);
    let top = listed.split_once('/').ok_or_else(unread)?.0;
    // It takes its name once it is whole.
    let part = dir.join(format!("part-{}", std::process::id()));
    std::fs::create_dir_all(&part).map_err(at(&part))?;
    let mut tar = Command::new("tar");
    tar.arg("-xzf").arg(&archive).arg("-C").arg(&part).args(["--strip-components", "1"]);
    tar.args(parts.iter().map(|part| format!("{top}/{part}")));
    if !tar.status().map_err(cause("tar"))?.success() {
        return Err(unread());
    }
    std::fs::rename(&part, &suite).map_err(at(&suite))?;
    Ok(suite)
}

/// Downloads the pinned tool `name` into `dir` and returns the archive's path.
///
/// # Errors
///
/// A download that fails or a checksum that differs.
pub fn fetch_pinned(root: &Path, name: &str, dir: &Path) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(at(dir))?;
    let fetched = Command::new("bash")
        .current_dir(root)
        .args(["scripts/fetch-pinned.sh", name])
        .arg(dir)
        .output()
        .map_err(cause("fetch-pinned.sh"))?;
    if !fetched.status.success() {
        return Err(format!("fetch-pinned.sh {name}: {}", String::from_utf8_lossy(&fetched.stderr)));
    }
    Ok(String::from_utf8_lossy(&fetched.stdout).trim().to_owned())
}

/// The official compiler's verdict on `source`, made into a project in the work folder `name`.
fn official_check(official: &dyn OfficialChecker, name: &str, source: &Path) -> Result<(), String> {
    official.check(&make_project(&work_dir(name)?, source)?)
}

/// The options of the command.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    /// The folder of the suite in `crates/rtc-tests`: `strict` when it is not given, or `lang`.
    pub suite: Option<String>,
    /// Build with `--release`.
    pub release: bool,
    /// Only this accepted row.
    pub row: Option<String>,
    /// Only the rejected program of this code.
    pub code: Option<String>,
    /// Write the `.out` of every accepted program with the reference engine instead of running the suite.
    pub record: bool,
}

impl Options {
    /// The variables that name the tools of the run, which are those of this machine when all of them are there.
    #[must_use]
    pub fn tools(&self) -> [&'static str; 2] {
        if self.record { ["RT_TSC", "RT_NODE"] } else { ["RT_TSC", "RT_COMPILER"] }
    }
}

/// The suites of programs: the language, and the notes of rt in the contracts.
const SUITES: [&str; 2] = ["strict", "lang"];

/// Reads `[--suite <name>] [--release] [--row <row>] [--code <code>]` or `--record`.
///
/// # Errors
///
/// An unknown argument or a flag without its value.
pub fn options(args: &[String]) -> Result<Options, String> {
    let mut out = Options::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--release" => out.release = true,
            "--record" => out.record = true,
            "--suite" => {
                let name = value()?;
                if !SUITES.contains(&name.as_str()) {
                    return Err(format!("strict-suite has no suite `{name}`"));
                }
                out.suite = Some(name);
            }
            "--row" => out.row = Some(value()?),
            "--code" => out.code = Some(value()?),
            other => {
                return Err(format!(
                    "strict-suite takes [--suite strict|lang] [--release] [--row <row>] [--code <code>] or --record, not `{other}`"
                ));
            }
        }
    }
    Ok(out)
}

/// The result of a run: the programs that passed, the failures with their reason, and the programs of a later
/// milestone with that milestone.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Rows and codes that passed.
    pub passed: Vec<String>,
    /// Rows and codes that failed, with the reason.
    pub failed: Vec<(String, String)>,
    /// Rows and codes of a milestone the compiler has not reached.
    pub not_due: Vec<(String, String)>,
}

/// The number of milestone `name` (`M1` is 1).
fn milestone_number(name: &str) -> Option<u32> {
    name.trim().strip_prefix('M')?.parse().ok()
}

/// The milestone a source states on its first line.
fn milestone_of(source: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(source).map_err(at(source))?;
    text.lines()
        .next()
        .and_then(|line| line.strip_prefix("// milestone: "))
        .map(|m| m.trim().to_owned())
        .filter(|m| milestone_number(m).is_some())
        .ok_or_else(|| "its first line is not `// milestone: M<n>`".to_owned())
}

/// The main module of a row made of several modules, `<row>/main.ts`.
const ROW_MAIN: &str = "main.ts";

/// The source of program `stem` in `folder`: `<stem>.ts`, or `<stem>/main.ts` for a row of several modules.
fn source_of(folder: &Path, stem: &str) -> PathBuf {
    let file = folder.join(format!("{stem}.ts"));
    if file.is_file() { file } else { folder.join(stem).join(ROW_MAIN) }
}

/// The programs of `folder`: the stems of its `.ts` files that are not `.fixed.ts` and the folders with a `main.ts`,
/// sorted; none when it is absent.
fn programs(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .map(|e| e.path())
        .filter_map(|path| {
            // A folder row is named by the folder, a file row by the file without `.ts`.
            let name = if path.join(ROW_MAIN).is_file() {
                path.file_name()
            } else if path.extension().is_some_and(|ext| ext == "ts") {
                path.file_stem()
            } else {
                None
            };
            name.and_then(|n| n.to_str()).map(str::to_owned)
        })
        .filter(|name| Path::new(name).extension().is_none_or(|ext| ext != "fixed"))
        .collect();
    out.sort();
    out
}

/// A folder of its own for the build of `name`.
fn work_dir(name: &str) -> Result<TempDir, String> {
    TempDir::new(&format!("strict-suite-work-{}", name.replace("::", "-").replace('/', "-")))
}

/// Checks an accepted program; `Err` is the reason it failed.
fn check_accepted(folder: &Path, row: &str, compiler: &dyn Compiler, release: bool) -> Result<(), String> {
    let expected = std::fs::read_to_string(folder.join(format!("{row}.out"))).map_err(|_| format!("no {row}.out"))?;
    // The executable is in the work folder, which lasts until the end.
    let work = work_dir(row)?;
    let exe = compiler.build(&source_of(folder, row), &work, release).map_err(|d| format!("does not compile:\n{d}"))?;
    let output = crate::ctx(bounded::output(bounded::on_one_core(&exe).env_remove("TZ")), exe.display())?;
    if !output.status.success() {
        return Err(format!("{} (stderr {:?})", output.status, String::from_utf8_lossy(&output.stderr)));
    }
    let got = String::from_utf8_lossy(&output.stdout);
    if got != expected {
        return Err(format!("expected {expected:?}, got {got:?}"));
    }
    Ok(())
}

/// Checks a rejected program and its rewrite; returns the failure of the program and the failure of the rewrite.
fn check_rejected(
    folder: &Path,
    name: &str,
    compiler: &dyn Compiler,
    release: bool,
) -> (Option<String>, Option<String>) {
    let code = code_of(name);
    let Ok(expected) = std::fs::read_to_string(folder.join(format!("{name}.expected"))) else {
        return (Some(format!("no {name}.expected")), None);
    };
    let fixed = source_of(folder, &format!("{name}.fixed"));
    if !fixed.is_file() {
        return (Some(format!("no {name}.fixed.ts")), None);
    }
    let program = match work_dir(&code).map(|dir| compiler.build(&source_of(folder, name), &dir, release)) {
        Err(e) => Some(e),
        Ok(Ok(_)) => Some("compiles, and it must be rejected".to_owned()),
        Ok(Err(got)) if got == expected => None,
        Ok(Err(got)) => Some(format!("expected the diagnostic {expected:?}, got {got:?}")),
    };
    let rewrite = match work_dir(&format!("{code}-fixed")).map(|dir| compiler.build(&fixed, &dir, release)) {
        Err(e) | Ok(Err(e)) => Some(e),
        Ok(Ok(_)) => None,
    };
    (program, rewrite)
}

/// Whether the program `source`, shown as `shown`, is due at milestone `reached` (`None` before M0); one that is not
/// goes to the list of later programs, and one without a milestone line to the failures, which `Err` reports.
fn is_due(source: &Path, shown: &str, reached: Option<u32>, outcome: &mut Outcome) -> Result<bool, ()> {
    match milestone_of(source) {
        Err(reason) => {
            outcome.failed.push((shown.to_owned(), reason));
            Err(())
        }
        Ok(m) if milestone_number(&m).is_some_and(|n| reached.is_some_and(|r| n <= r)) => Ok(true),
        Ok(m) => {
            outcome.not_due.push((shown.to_owned(), m));
            Ok(false)
        }
    }
}

/// The divergence a program states in its leading comments (`// divergence: JD-006`): rt prints its `.out`, written by
/// hand, and the reference engine prints its `.js.out`.
fn divergence_of(source: &Path) -> Option<String> {
    let text = std::fs::read_to_string(source).ok()?;
    text.lines()
        .take_while(|line| line.starts_with("//"))
        .find_map(|line| line.strip_prefix("// divergence: "))
        .map(|id| id.trim().to_owned())
}

/// Checks that the divergent row `row` has both outputs and that they differ.
fn check_divergence(folder: &Path, row: &str, divergence: &str) -> Result<(), String> {
    let engine = std::fs::read_to_string(folder.join(format!("{row}.js.out")))
        .map_err(|_| format!("no {row}.js.out: run strict-suite --record"))?;
    let rt = std::fs::read_to_string(folder.join(format!("{row}.out"))).map_err(|_| format!("no {row}.out"))?;
    if rt == engine {
        return Err(format!("the output of rt does not differ from the engine's, so {divergence} does not apply"));
    }
    Ok(())
}

/// Checks the accepted program `row`: the official compiler always, `rt` when the row is due.
fn run_accepted(ctx: &Run<'_>, row: &str, outcome: &mut Outcome) {
    let source = source_of(&ctx.accepted_dir, row);
    let Ok(due) = is_due(&source, row, ctx.reached, outcome) else {
        return;
    };
    if let Some(divergence) = divergence_of(&source)
        && let Err(reason) = check_divergence(&ctx.accepted_dir, row, &divergence)
    {
        outcome.failed.push((format!("{row} (divergence)"), reason));
    }
    let by_tsc = ctx.official.map_or(Ok(()), |tsc| official_check(tsc, &format!("{row}-tsc"), &source));
    let by_rt = if due { check_accepted(&ctx.accepted_dir, row, ctx.compiler, ctx.release) } else { Ok(()) };
    if due && by_rt.is_ok() && by_tsc.is_ok() {
        outcome.passed.push(row.to_owned());
    }
    if let Err(reason) = by_rt {
        outcome.failed.push((row.to_owned(), reason));
    }
    if let Err(reason) = by_tsc {
        outcome.failed.push((format!("{row} (tsc)"), reason));
    }
}

/// Checks the rejected program `name`: the official compiler on its rewrite always, `rt` when it is due.
fn run_rejected(ctx: &Run<'_>, name: &str, outcome: &mut Outcome) {
    let code = code_of(name);
    let Ok(due) = is_due(&source_of(&ctx.rejected_dir, name), &code, ctx.reached, outcome) else {
        return;
    };
    let fixed = source_of(&ctx.rejected_dir, &format!("{name}.fixed"));
    let by_tsc = match ctx.official {
        Some(tsc) if fixed.is_file() => official_check(tsc, &format!("{code}-fixed-tsc"), &fixed).err(),
        _ => None,
    };
    if due {
        let (program, rewrite) = check_rejected(&ctx.rejected_dir, name, ctx.compiler, ctx.release);
        record_rejected(&code, program, rewrite, by_tsc, outcome);
    } else if let Some(reason) = by_tsc {
        outcome.failed.push((format!("{code} (fixed, tsc)"), reason));
    }
}

/// What a run needs for each program.
struct Run<'a> {
    accepted_dir: PathBuf,
    rejected_dir: PathBuf,
    reached: Option<u32>,
    compiler: &'a dyn Compiler,
    official: Option<&'a dyn OfficialChecker>,
    release: bool,
}

/// Records the result of the rejected program `code`, of its rewrite and of the official compiler on the rewrite.
fn record_rejected(
    code: &str,
    program: Option<String>,
    rewrite: Option<String>,
    by_tsc: Option<String>,
    outcome: &mut Outcome,
) {
    if program.is_none() && rewrite.is_none() && by_tsc.is_none() {
        outcome.passed.push(code.to_owned());
    }
    if let Some(reason) = program {
        outcome.failed.push((code.to_owned(), reason));
    }
    if let Some(reason) = rewrite {
        outcome.failed.push((format!("{code} (fixed)"), reason));
    }
    if let Some(reason) = by_tsc {
        outcome.failed.push((format!("{code} (fixed, tsc)"), reason));
    }
}

/// Runs the suite in `suite` with `compiler` on the programs whose milestone the compiler has reached, and with
/// `official`, when given, on every accepted program and every rewrite. `MILESTONE` holds `none` until the compiler
/// reaches M0.
///
/// # Errors
///
/// A missing or invalid `MILESTONE`, and a row or code asked for that the suite does not have.
pub fn run(
    suite: &Path,
    compiler: &dyn Compiler,
    official: Option<&dyn OfficialChecker>,
    options: &Options,
) -> Result<Outcome, String> {
    let reached_text =
        std::fs::read_to_string(suite.join(MILESTONE_FILE)).map_err(|e| format!("{MILESTONE_FILE}: {e}"))?;
    let reached = match reached_text.trim() {
        "none" => None,
        text => Some(milestone_number(text).ok_or(format!("{MILESTONE_FILE} names neither a milestone nor none"))?),
    };
    let ctx = Run {
        accepted_dir: suite.join("accepted"),
        rejected_dir: suite.join("rejected"),
        reached,
        compiler,
        official,
        release: options.release,
    };
    let mut accepted = programs(&ctx.accepted_dir);
    let mut rejected = programs(&ctx.rejected_dir);
    if options.row.is_some() || options.code.is_some() {
        accepted.retain(|row| options.row.as_deref() == Some(row));
        rejected.retain(|name| options.code.as_deref() == Some(code_of(name).as_str()));
        if accepted.is_empty() && rejected.is_empty() {
            return Err(format!("the suite has no row {:?} and no code {:?}", options.row, options.code));
        }
    }
    let mut outcome = Outcome::default();
    for row in &accepted {
        run_accepted(&ctx, row, &mut outcome);
    }
    for name in &rejected {
        run_rejected(&ctx, name, &mut outcome);
    }
    Ok(outcome)
}

/// The command `cargo xtask strict-suite` on this host, with the compiler `rt`, the official compiler `tsc` and, to
/// record, the Node.js that `node` gives. Returns the report it prints, or the report and the count of failures.
///
/// # Errors
///
/// The report when a program fails, and the error of a suite that cannot run or a tool that cannot be found.
pub fn command(
    suite: &Path,
    options: &Options,
    rt: &Path,
    tsc: &Path,
    node: &dyn Fn() -> Result<PathBuf, String>,
) -> Result<String, String> {
    if options.record {
        let reference = NodeReference { tsc: tsc.to_path_buf(), node: node()? };
        let rows = record(suite, &reference)?;
        return Ok(format!("strict-suite: wrote the output of {} accepted programs\n", rows.len()));
    }
    let compiler = RtCompiler { rt: rt.to_path_buf() };
    let outcome = run(suite, &compiler, Some(&Tsc { exe: tsc.to_path_buf() }), options)?;
    let mut report = String::new();
    for (name, milestone) in &outcome.not_due {
        let _ = writeln!(report, "strict-suite: {name} is due at {milestone}");
    }
    for (name, reason) in &outcome.failed {
        let _ = writeln!(report, "strict-suite: {name} FAILED: {reason}");
    }
    let (passed, failed, later) = (outcome.passed.len(), outcome.failed.len(), outcome.not_due.len());
    let _ = writeln!(report, "strict-suite: {passed} passed, {failed} failed, {later} due later");
    if outcome.failed.is_empty() { Ok(report) } else { Err(format!("{report}{failed} programs failed")) }
}

/// The error of an operation on `path`: the path and the cause.
pub(crate) fn at(path: &Path) -> impl FnOnce(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// The error of starting the program `what`: its name and the cause.
fn cause(what: &'static str) -> impl FnOnce(std::io::Error) -> String {
    move |e| format!("{what}: {e}")
}
