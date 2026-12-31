//! A program run by both sides, and the verdict on what they printed.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::bounded::{self, Stop};
use crate::strict_suite::{Compiler, at};
use crate::temp::TempDir;

/// What a program states in its first comments when both sides differ on purpose.
const DIVERGENCE: &str = "// divergence: ";
/// What it states when its numbers may differ in the last place, where ECMAScript leaves the precision to each engine.
const TOLERANCE: &str = "// float-tolerance";

/// A program of the suite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Its area.
    pub area: String,
    /// Its file; `main.ts` of its folder when it has several modules.
    pub path: PathBuf,
    /// The seed it was generated with.
    pub seed: Option<u64>,
}

/// What a program did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    /// What it printed.
    pub stdout: String,
    /// What it wrote in the error stream. Both sides have to write something or nothing, and the text is their own.
    pub errors: String,
    /// Its exit code; none when a signal ended it.
    pub code: Option<i32>,
}

impl From<Output> for Ran {
    fn from(output: Output) -> Self {
        Self {
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            errors: String::from_utf8_lossy(&output.stderr).into_owned(),
            code: output.status.code(),
        }
    }
}

/// The reference engine.
pub trait Engine: Sync {
    /// What `source` does in the engine. `work` is a folder for its files.
    ///
    /// # Errors
    ///
    /// A program that cannot be emitted, or an engine that cannot run.
    fn run(&self, source: &Path, work: &Path) -> Result<Ran, String>;

    /// The errors that the official compiler finds in the types of `sources`, one in each line that starts with the path
    /// of its file.
    ///
    /// # Errors
    ///
    /// A compiler that cannot run.
    fn check(&self, sources: &[PathBuf]) -> Result<String, String>;
}

/// The result of a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Both sides do the same.
    Same,
    /// They differ as the divergence with this id says.
    Divergence(String),
    /// They differ, in this way and with the reason.
    Different(Failure, String),
}

/// How a program fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Both sides do another thing.
    Output,
    /// rt does not compile it.
    Compilation,
    /// Two runs of the same side do another thing, or its files do not say what happens.
    Program,
}

impl Verdict {
    /// Whether the gate fails.
    #[must_use]
    pub fn is_failure(&self) -> bool {
        matches!(self, Self::Different(..))
    }
}

/// A program with its result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The program.
    pub program: Program,
    /// Its result.
    pub verdict: Verdict,
}

/// The programs in `folder`, those of `area`: its `.ts` files and the folders with a `main.ts`, in order.
#[must_use]
pub fn programs(folder: &Path, area: &str) -> Vec<Program> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|path| {
            let main = path.join("main.ts");
            if main.is_file() { Some(main) } else { path.extension().is_some_and(|e| e == "ts").then_some(path) }
        })
        .collect();
    paths.sort();
    paths.into_iter().map(|path| Program { area: area.to_owned(), path, seed: None }).collect()
}

/// Runs programs on both sides.
pub struct Runner<'r> {
    /// The compiler `rt`.
    pub compiler: &'r (dyn Compiler + Sync),
    /// The reference engine.
    pub engine: &'r dyn Engine,
    /// Only the release build.
    pub release_only: bool,
    /// The folders of the builds stay.
    pub keep: bool,
}

impl Runner<'_> {
    /// The results of `programs`, in their order, with `workers` at once.
    ///
    /// # Errors
    ///
    /// A tool that cannot run.
    pub fn run(&self, programs: &[Program], workers: usize) -> Result<Vec<Report>, String> {
        let next = AtomicUsize::new(0);
        let done: Mutex<Vec<(usize, Result<Report, String>)>> = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..workers.clamp(1, programs.len().max(1)) {
                scope.spawn(|| {
                    while let Some((at, program)) = {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        programs.get(at).map(|program| (at, program))
                    } {
                        let report = self.judge(program);
                        done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((at, report));
                    }
                });
            }
        });
        let mut done = done.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
        done.sort_by_key(|(at, _)| *at);
        done.into_iter().map(|(_, report)| report).collect()
    }

    /// The result of `program`.
    ///
    /// # Errors
    ///
    /// A tool that cannot run.
    pub fn judge(&self, program: &Program) -> Result<Report, String> {
        let text = std::fs::read_to_string(&program.path).map_err(at(&program.path))?;
        let work = TempDir::new("differential")?;
        let engine = self.engine.run(&program.path, &work)?;
        let verdict = self.verdict(program, &text, &engine, &work)?;
        if self.keep {
            println!("differential: {} is in {}", program.path.display(), work.keep().display());
        }
        Ok(Report { program: program.clone(), verdict })
    }

    fn verdict(&self, program: &Program, text: &str, engine: &Ran, work: &TempDir) -> Result<Verdict, String> {
        if let Some(why) = difference(engine, &self.engine.run(&program.path, work)?, false) {
            return Ok(Verdict::Different(Failure::Program, format!("a second run of the engine is another: {why}")));
        }
        let divergence = stated(text, DIVERGENCE);
        if let Some(id) = divergence
            && let Some(why) = departs(engine, &program.path.with_extension("js.out"))
        {
            return Ok(Verdict::Different(Failure::Program, format!("{id}: the engine {why}")));
        }
        for release in [false, true].into_iter().filter(|release| *release || !self.release_only) {
            let side = if release { "release" } else { "development" };
            let folder = work.join(side);
            std::fs::create_dir_all(&folder).map_err(at(&folder))?;
            let found = match self.compiler.build(&program.path, &folder, release) {
                Ok(exe) => compared(&program.path, (text, release), engine, &exe)?,
                Err(errors) if divergence.is_some() && is_refused_as_said(program, &errors) => None,
                Err(errors) => Some((Failure::Compilation, errors)),
            };
            if let Some((failure, why)) = found {
                return Ok(Verdict::Different(failure, format!("{side} build: {why}")));
            }
        }
        Ok(divergence.map_or(Verdict::Same, |id| Verdict::Divergence(id.to_owned())))
    }

    /// What each side prints for `program`, by the extension of its file: `rt.out` and `js.out`.
    ///
    /// # Errors
    ///
    /// A tool that cannot run.
    pub fn outputs(&self, program: &Program) -> Result<[(&'static str, String); 2], String> {
        let work = TempDir::new("differential-outputs")?;
        let engine = self.engine.run(&program.path, &work)?;
        let ours = match self.compiler.build(&program.path, &work, self.release_only) {
            Ok(exe) => execute(&exe)?.map_or_else(|why| why, |ran| ran.stdout),
            Err(errors) => errors,
        };
        Ok([("rt.out", ours), ("js.out", engine.stdout)])
    }
}

/// What is wrong in what `exe`, a build of the program at `path`, does; none when it is as it must be.
fn compared(
    path: &Path,
    (text, release): (&str, bool),
    engine: &Ran,
    exe: &Path,
) -> Result<Option<(Failure, String)>, String> {
    let (ran, again) = match (execute(exe)?, execute(exe)?) {
        (Ok(ran), Ok(again)) => (ran, again),
        (Err(why), _) | (_, Err(why)) => return Ok(Some((Failure::Output, why))),
    };
    if let Some(why) = difference(&ran, &again, false) {
        return Ok(Some((Failure::Program, format!("a second run is another: {why}"))));
    }
    let Some(id) = stated(text, DIVERGENCE) else {
        let is_tolerant = stated(text, TOLERANCE).is_some();
        return Ok(difference(engine, &ran, is_tolerant).map(|why| (Failure::Output, why)));
    };
    if let Some(why) = departs(&ran, &printed_by_rt(path, release)) {
        return Ok(Some((Failure::Output, why)));
    }
    let is_hidden = ran == *engine;
    Ok(is_hidden.then(|| (Failure::Program, format!("{id} does not show: both sides do the same"))))
}

/// The file with what rt prints for a program that shows a divergence. A release build may have one of its own.
fn printed_by_rt(path: &Path, release: bool) -> PathBuf {
    let own = path.with_extension("release.out");
    if release && own.is_file() { own } else { path.with_extension("rt.out") }
}

/// Whether the file of what rt prints for `program` has instead the codes of the errors of its compilation, one in each
/// line as `error[<code>]`, and `errors` has them all.
fn is_refused_as_said(program: &Program, errors: &str) -> bool {
    let said = std::fs::read_to_string(program.path.with_extension("rt.out")).unwrap_or_default();
    said.starts_with("error[") && said.lines().all(|code| errors.contains(code))
}

/// Runs the executable `exe` in the zone that rt has without `TZ` (JD-012). The inner error is why it was killed.
fn execute(exe: &Path) -> Result<Result<Ran, String>, String> {
    match bounded::output(bounded::on_one_core(exe).env("TZ", "UTC")) {
        Ok(output) => Ok(Ok(output.into())),
        Err(stop @ Stop::Memory(_)) => Ok(Err(stop.to_string())),
        Err(Stop::Io(error)) => Err(at(exe)(error)),
    }
}

/// What follows `mark` in one of the first comments of `text`.
fn stated<'t>(text: &'t str, mark: &str) -> Option<&'t str> {
    let comments = text.lines().take_while(|line| line.starts_with("//"));
    comments.filter_map(|line| line.strip_prefix(mark)).map(str::trim).next()
}

/// How what `ran` printed departs from the file `expected`; none when it does not.
fn departs(ran: &Ran, expected: &Path) -> Option<String> {
    match std::fs::read_to_string(expected) {
        Ok(text) => first_difference(text.trim_end_matches('\n'), ran.stdout.trim_end_matches('\n'), false)
            .map(|why| format!("does not print its file: {why}")),
        Err(error) => Some(format!("has no {}: {error}", expected.display())),
    }
}

/// How `ran` differs from `expected`; none when it does the same.
#[must_use]
pub fn difference(expected: &Ran, ran: &Ran, is_tolerant: bool) -> Option<String> {
    if let Some(why) = first_difference(&expected.stdout, &ran.stdout, is_tolerant) {
        return Some(why);
    }
    if expected.code != ran.code {
        return Some(format!("the exit code is {:?}, not {:?}", ran.code, expected.code));
    }
    match (expected.errors.lines().next(), ran.errors.lines().next()) {
        (None, Some(line)) => Some(format!("it writes in the error stream: {line}")),
        (Some(line), None) => Some(format!("it does not write in the error stream, and the engine does: {line}")),
        _ => None,
    }
}

/// The first line of `ran` that differs from the one of `expected`, with both.
fn first_difference(expected: &str, ran: &str, is_tolerant: bool) -> Option<String> {
    let mut sides = (expected.split('\n'), ran.split('\n'));
    for number in 1.. {
        match (sides.0.next(), sides.1.next()) {
            (None, None) => return None,
            (one, other) if one == other => {}
            (Some(one), Some(other)) if is_tolerant && are_near(one, other) => {}
            (one, other) => {
                let shown = |line: Option<&str>| line.map_or("nothing".to_owned(), |line| format!("{line:?}"));
                return Some(format!("line {number}\n  - {}\n  + {}", shown(one), shown(other)));
            }
        }
    }
    None
}

/// Whether two lines are the same but for the last place of their numbers.
fn are_near(one: &str, other: &str) -> bool {
    let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let (one, other) = (words(one), words(other));
    one.len() == other.len()
        && one.iter().zip(&other).all(|(one, other)| {
            one == other
                || match (one.parse::<f64>(), other.parse::<f64>()) {
                    (Ok(a), Ok(b)) => [a.next_up(), a.next_down()].iter().any(|near| near.to_bits() == b.to_bits()),
                    _ => false,
                }
        })
}
