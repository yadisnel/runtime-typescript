//! The runner of `cargo xtask strict-suite` (003 FR-027, SC-003). Every accepted program `accepted/<row>.ts` must
//! compile, exit with code 0 and print exactly its `<row>.out`; every rejected program `rejected/<name>.ts` must fail to
//! compile with exactly the diagnostic of its `<name>.expected`, and its `<name>.fixed.ts` must compile. A rejected
//! program is named after its code without the `strict::` prefix. Each program states its milestone on its first line
//! (`// milestone: M1`); the programs of a milestone above the one in `MILESTONE`, which the compiler has reached, are
//! listed apart and not run, because they are written before the compiler supports them (D-010).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The prefix of the strict codes, left out of the file names of the rejected programs.
pub const CODE_PREFIX: &str = "strict::";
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

/// The project files of `rt new` copied into each program's project (003 T003, T004).
pub const TEMPLATE_FILES: [&str; 2] = ["tsconfig.json", "rt-env.d.ts"];
/// The folder of the `rt new` templates, from the repository root.
pub const TEMPLATES: &str = "crates/rt-cli/templates/new";
/// The manifest of each program's project (040 `rt.toml`).
const PROJECT_MANIFEST: &str = "[package]\nname = \"strict\"\nversion = \"0.0.0\"\n";

/// The compiler `rt`: each program becomes `src/main.ts` of a project made from the `rt new` templates, built with
/// `rt build --out` (040).
pub struct RtCompiler {
    /// The `rt` executable.
    pub rt: PathBuf,
    /// The folder of the templates.
    pub templates: PathBuf,
}

impl Compiler for RtCompiler {
    fn build(&self, source: &Path, out_dir: &Path, release: bool) -> Result<PathBuf, String> {
        let project = out_dir.join("project");
        let bin = out_dir.join("bin");
        let fail = |what: &Path, e: std::io::Error| format!("{}: {e}", what.display());
        std::fs::create_dir_all(project.join("src")).map_err(|e| fail(&project, e))?;
        for name in TEMPLATE_FILES {
            std::fs::copy(self.templates.join(name), project.join(name))
                .map_err(|e| fail(&self.templates.join(name), e))?;
        }
        std::fs::write(project.join("rt.toml"), PROJECT_MANIFEST).map_err(|e| fail(&project, e))?;
        std::fs::copy(source, project.join("src/main.ts")).map_err(|e| fail(source, e))?;
        let mut command = Command::new(&self.rt);
        command.current_dir(&project).arg("build").arg("--out").arg(&bin);
        if release {
            command.arg("--release");
        }
        let output = command.output().map_err(|e| format!("{}: {e}", self.rt.display()))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        let built: Vec<PathBuf> =
            std::fs::read_dir(&bin).map_err(|e| fail(&bin, e))?.flatten().map(|e| e.path()).collect();
        match built.as_slice() {
            [exe] => Ok(exe.clone()),
            _ => Err(format!("`rt build` left {} files in {}, not one executable", built.len(), bin.display())),
        }
    }
}

/// The options of the command.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    /// Build with `--release`.
    pub release: bool,
    /// Only this accepted row.
    pub row: Option<String>,
    /// Only the rejected program of this code.
    pub code: Option<String>,
}

/// Reads `[--release] [--row <row>] [--code <code>]`.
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
            "--row" => out.row = Some(value()?),
            "--code" => out.code = Some(value()?),
            other => {
                return Err(format!("strict-suite takes [--release] [--row <row>] [--code <code>], not `{other}`"));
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
    let text = std::fs::read_to_string(source).map_err(|e| format!("{}: {e}", source.display()))?;
    text.lines()
        .next()
        .and_then(|line| line.strip_prefix("// milestone: "))
        .map(|m| m.trim().to_owned())
        .filter(|m| milestone_number(m).is_some())
        .ok_or_else(|| "its first line is not `// milestone: M<n>`".to_owned())
}

/// The programs of `folder`: the stems of its `.ts` files that are not `.fixed.ts`, sorted; none when it is absent.
fn programs(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ts"))
        .filter_map(|path| path.file_stem().and_then(|stem| stem.to_str()).map(str::to_owned))
        .filter(|stem| Path::new(stem).extension().is_none_or(|ext| ext != "fixed"))
        .collect();
    out.sort();
    out
}

/// A folder of its own for the build of `name`.
fn work_dir(name: &str) -> Result<PathBuf, String> {
    let dir =
        std::env::temp_dir().join(format!("rt-strict-suite-work-{}", std::process::id())).join(name.replace("::", "-"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Checks an accepted program; `Err` is the reason it failed.
fn check_accepted(folder: &Path, row: &str, compiler: &dyn Compiler, release: bool) -> Result<(), String> {
    let expected = std::fs::read_to_string(folder.join(format!("{row}.out"))).map_err(|_| format!("no {row}.out"))?;
    let exe = compiler
        .build(&folder.join(format!("{row}.ts")), &work_dir(row)?, release)
        .map_err(|d| format!("does not compile:\n{d}"))?;
    let output = Command::new(&exe).output().map_err(|e| format!("{}: {e}", exe.display()))?;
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
    let code = format!("{CODE_PREFIX}{name}");
    let Ok(expected) = std::fs::read_to_string(folder.join(format!("{name}.expected"))) else {
        return (Some(format!("no {name}.expected")), None);
    };
    let fixed = folder.join(format!("{name}.fixed.ts"));
    if !fixed.is_file() {
        return (Some(format!("no {name}.fixed.ts")), None);
    }
    let program = match work_dir(&code).map(|dir| compiler.build(&folder.join(format!("{name}.ts")), &dir, release)) {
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

/// Whether the program `source`, shown as `shown`, is due at milestone `reached`; one that is not goes to the list of
/// later programs, and one without a milestone line to the failures.
fn is_due(source: &Path, shown: &str, reached: u32, outcome: &mut Outcome) -> bool {
    match milestone_of(source) {
        Err(reason) => {
            outcome.failed.push((shown.to_owned(), reason));
            false
        }
        Ok(m) if milestone_number(&m).is_some_and(|n| n > reached) => {
            outcome.not_due.push((shown.to_owned(), m));
            false
        }
        Ok(_) => true,
    }
}

/// Records the result of the rejected program `code` and of its rewrite.
fn record_rejected(code: &str, program: Option<String>, rewrite: Option<String>, outcome: &mut Outcome) {
    if program.is_none() && rewrite.is_none() {
        outcome.passed.push(code.to_owned());
    }
    if let Some(reason) = program {
        outcome.failed.push((code.to_owned(), reason));
    }
    if let Some(reason) = rewrite {
        outcome.failed.push((format!("{code} (fixed)"), reason));
    }
}

/// Runs the suite in `suite` with `compiler`.
///
/// # Errors
///
/// A missing or invalid `MILESTONE`, and a row or code asked for that the suite does not have.
pub fn run(suite: &Path, compiler: &dyn Compiler, options: &Options) -> Result<Outcome, String> {
    let reached_text =
        std::fs::read_to_string(suite.join(MILESTONE_FILE)).map_err(|e| format!("{MILESTONE_FILE}: {e}"))?;
    let reached = milestone_number(&reached_text).ok_or(format!("{MILESTONE_FILE} does not name a milestone"))?;
    let (accepted_dir, rejected_dir) = (suite.join("accepted"), suite.join("rejected"));
    let mut accepted = programs(&accepted_dir);
    let mut rejected = programs(&rejected_dir);
    if options.row.is_some() || options.code.is_some() {
        accepted.retain(|row| options.row.as_deref() == Some(row));
        rejected.retain(|name| options.code.as_deref() == Some(format!("{CODE_PREFIX}{name}").as_str()));
        if accepted.is_empty() && rejected.is_empty() {
            return Err(format!("the suite has no row {:?} and no code {:?}", options.row, options.code));
        }
    }
    let mut outcome = Outcome::default();
    for row in &accepted {
        if is_due(&accepted_dir.join(format!("{row}.ts")), row, reached, &mut outcome) {
            match check_accepted(&accepted_dir, row, compiler, options.release) {
                Ok(()) => outcome.passed.push(row.clone()),
                Err(reason) => outcome.failed.push((row.clone(), reason)),
            }
        }
    }
    for name in &rejected {
        let code = format!("{CODE_PREFIX}{name}");
        if is_due(&rejected_dir.join(format!("{name}.ts")), &code, reached, &mut outcome) {
            let (program, rewrite) = check_rejected(&rejected_dir, name, compiler, options.release);
            record_rejected(&code, program, rewrite, &mut outcome);
        }
    }
    Ok(outcome)
}
