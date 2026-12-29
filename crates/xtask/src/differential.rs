//! `cargo xtask differential` (020): the programs of `crates/rtc-tests/differential`, and generated ones, run by rt and
//! by the reference engine, which must print the same.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::strict_suite::{RtCompiler, at};

pub mod generator;
pub mod minimize;
pub mod node;
pub mod runner;

use runner::{Failure, Program, Report, Runner, Verdict};

/// The folder of the corpora.
pub const FOLDER: &str = "crates/rtc-tests/differential";
/// The declarations of the native types that a new project has.
const ENVIRONMENT: &str = "crates/rt-project/templates/new/rt-env.d.ts";
/// The areas of the corpora (020 FR-001), and `found`, the programs that differed once.
pub const AREAS: [&str; 19] = [
    "numbers",
    "strings",
    "arrays",
    "collections",
    "objects",
    "classes",
    "closures",
    "async",
    "generators",
    "exceptions",
    "json",
    "dates",
    "regexp",
    "intl",
    "iterators",
    "typed-arrays",
    "modules",
    "stdlib-ts",
    "found",
];

/// The options of the command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The areas to run; every one when it is empty.
    pub corpus: Vec<String>,
    /// How many programs are generated.
    pub generate: u64,
    /// The seed of the first one.
    pub seed: u64,
    /// Only the release build.
    pub release_only: bool,
    /// The folders of the builds stay.
    pub keep: bool,
}

/// Reads `[--corpus <area,...>] [--generate <n>] [--seed <s>] [--release-only] [--keep]`.
///
/// # Errors
///
/// An unknown argument or area, and a flag without its value.
pub fn options(args: &[String]) -> Result<Options, String> {
    let mut out = Options { seed: 1, ..Options::default() };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().ok_or_else(|| format!("{arg} needs a value"));
        let number = |text: &String| text.parse::<u64>().map_err(|_| format!("{arg} takes a number, not `{text}`"));
        match arg.as_str() {
            "--corpus" => out.corpus = value()?.split(',').map(str::to_owned).collect(),
            "--generate" => out.generate = number(value()?)?,
            "--seed" => out.seed = number(value()?)?,
            "--release-only" => out.release_only = true,
            "--keep" => out.keep = true,
            other => {
                return Err(format!(
                    "differential takes [--corpus <area,...>] [--generate <n>] [--seed <s>] [--release-only] [--keep], \
                     not `{other}`"
                ));
            }
        }
    }
    match out.corpus.iter().find(|area| !AREAS.contains(&area.as_str())) {
        Some(area) => Err(format!("differential has no area `{area}`")),
        None => Ok(out),
    }
}

/// The programs of the areas that `options` asks for, in order. An area without a folder has none.
#[must_use]
pub fn corpora(folder: &Path, options: &Options) -> Vec<Program> {
    let areas = AREAS.iter().filter(|area| options.corpus.is_empty() || options.corpus.iter().any(|one| one == *area));
    areas.flat_map(|area| runner::programs(&folder.join(area), area)).collect()
}

/// The tools of a run.
pub struct Tools {
    /// The `rt` executable.
    pub rt: PathBuf,
    /// The official compiler.
    pub tsc: PathBuf,
    /// The reference engine.
    pub node: PathBuf,
}

/// Runs the corpora and the generated programs that `options` asks for, and gives the report.
///
/// # Errors
///
/// The report when a program differs, and a tool that cannot run.
pub fn command(root: &Path, options: &Options, tools: Tools, workers: usize) -> Result<String, String> {
    let folder = root.join(FOLDER);
    let compiler = RtCompiler { rt: tools.rt };
    let engine = node::Node {
        tsc: tools.tsc,
        node: tools.node,
        library: root.join("std"),
        shims: folder.join("shims"),
        environment: root.join(ENVIRONMENT),
    };
    let runner =
        Runner { compiler: &compiler, engine: &engine, release_only: options.release_only, keep: options.keep };
    let mut reports = Vec::new();
    // The corpora run too when programs are generated only if an area is named.
    if options.generate == 0 || !options.corpus.is_empty() {
        reports.extend(runner.run(&corpora(&folder, options), workers)?);
    }
    if options.generate > 0 {
        reports.extend(generated(&runner, &folder.join("found"), options, workers)?);
    }
    let text = summary(&reports);
    if reports.iter().any(|report| report.verdict.is_failure()) { Err(text) } else { Ok(text) }
}

/// Runs the programs of the seeds from `options.seed` on. One that differs is made smaller and kept in `found`.
fn generated(runner: &Runner<'_>, found: &Path, options: &Options, workers: usize) -> Result<Vec<Report>, String> {
    let work = crate::temp::TempDir::new("differential-generated")?;
    let seeds = options.seed..options.seed.saturating_add(options.generate);
    let mut programs = Vec::new();
    for seed in seeds {
        let path = work.join(format!("seed-{seed}.ts"));
        std::fs::write(&path, generator::program(seed)).map_err(at(&path))?;
        programs.push(Program { area: "generated".to_owned(), path, seed: Some(seed) });
    }
    let paths: Vec<PathBuf> = programs.iter().map(|program| program.path.clone()).collect();
    let errors = runner.engine.check(&paths)?;
    if let Some(error) = errors.lines().next() {
        return Err(format!("differential: the generator writes a program with an error of types: {error}"));
    }
    let mut reports = runner.run(&programs, workers)?;
    for report in reports.iter_mut().filter(|report| report.verdict.is_failure()) {
        report.program = keep(runner, found, &report.program, &work)?;
    }
    Ok(reports)
}

/// Writes in `found` the smallest program that still differs as `program` does, with its seed and what each side printed.
fn keep(runner: &Runner<'_>, found: &Path, program: &Program, work: &Path) -> Result<Program, String> {
    let text = std::fs::read_to_string(&program.path).map_err(at(&program.path))?;
    let trial = Program { path: work.join("trial.ts"), ..program.clone() };
    let failure = |program: &Program| runner.judge(program).ok().and_then(|report| cause(&report.verdict));
    let wanted = failure(program);
    let differs = |text: &str| std::fs::write(&trial.path, text).is_ok() && failure(&trial) == wanted;
    let small = minimize::smallest(&text, &differs);
    let seed = program.seed.unwrap_or_default();
    let kept = Program { path: found.join(format!("seed-{seed}.ts")), ..program.clone() };
    std::fs::create_dir_all(found).map_err(at(found))?;
    std::fs::write(&kept.path, format!("// Made with the seed {seed} and minimized.\n{small}"))
        .map_err(at(&kept.path))?;
    for (extension, output) in runner.outputs(&kept)? {
        let path = kept.path.with_extension(extension);
        std::fs::write(&path, output).map_err(at(&path))?;
    }
    Ok(kept)
}

/// What makes a failure the same one in a smaller program: how it fails and, when it does not compile, the first line
/// of the errors.
fn cause(verdict: &Verdict) -> Option<(Failure, String)> {
    let Verdict::Different(failure, why) = verdict else { return None };
    let is_compilation = *failure == Failure::Compilation;
    Some((*failure, why.lines().next().filter(|_| is_compilation).unwrap_or_default().to_owned()))
}

/// The lines of the programs that failed, with the command that runs each one alone, and the count of every verdict.
#[must_use]
pub fn summary(reports: &[Report]) -> String {
    let mut out = String::new();
    let (mut same, mut divergent, mut failed) = (0, 0, 0);
    for report in reports {
        match &report.verdict {
            Verdict::Same => same += 1,
            Verdict::Divergence(_) => divergent += 1,
            Verdict::Different(_, why) => {
                failed += 1;
                let again = match report.program.seed {
                    Some(seed) => format!("--generate 1 --seed {seed}"),
                    None => format!("--corpus {}", report.program.area),
                };
                let _ = writeln!(out, "differential: {} differs: {why}", report.program.path.display());
                let _ = writeln!(out, "  cargo xtask differential {again}");
            }
        }
    }
    let _ = writeln!(out, "differential: {same} the same, {divergent} divergences, {failed} different");
    out
}
