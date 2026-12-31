//! `cargo xtask test262`: the conformance suite of ECMAScript over the members of the contracts.
//!
//! With `--select` it reads the pinned suite, rewrites each test of a built-in of the contracts as a module of rt
//! ([`rewrite`]) and keeps the ones that the official compiler accepts, that use no construct outside the subset and
//! that say the same after the rewrite: the reference engine passes them, or it does not pass the original either,
//! which is a defect of the engine unless the test is of a proposal. The names go to `crates/rt-std-lang/test262/selection.tsv`, with
//! how many tests of each folder were left out and why. A test that the official compiler accepts and rt's checker
//! refuses with a type error stays: it is a defect of rt.
//!
//! Without it, it builds and runs the tests kept: each one ends with code 0 when it passes. Those of `divergences.tsv`,
//! a line `<test>\t<reason>` for each one that rt does not pass on purpose, have to fail: one that passes is no
//! divergence any more. Those of `failing.tsv`, with the cause, are the defects that are known: they have to fail too, so
//! that the command says it when one passes; with `--cause <text>` it runs only those of a cause, and says what each one
//! still does. The tests that a strict rule refuses are in `refused.tsv` with their rule,
//! and each run checks that it still refuses them.

pub(crate) mod rewrite;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

pub use rewrite::{rewrite, unlisted};

use crate::bounded;
use crate::ctx;
use crate::judge::{Candidate, DIVERGENCES, Source, apart, each, place, typed, write};
pub use crate::judge::{Judged, Types, kept, selection};
use crate::refused::{self, REFUSED, Refused, changed, listed, strict_rule, table};
use crate::strict_suite::{Compiler, extract_pinned};
use crate::temp::TempDir;

/// The folder of the selection and of the harness, under the repository.
pub const FOLDER: &str = "crates/rt-std-lang/test262";
/// The contracts whose members the tests are of.
const CONTRACTS: &str = "contracts/language";
/// The harness with types, in [`FOLDER`].
const HARNESS: &str = "harness.ts";
/// The tests kept that fail by a defect of rt, with its cause, in [`FOLDER`].
const FAILING: &str = "failing.tsv";
/// The files of the harness of the suite that [`HARNESS`] and the rewrite stand for.
const HARNESS_FILES: [&str; 14] = [
    "assert.js",
    "assertRelativeDateMs.js",
    "asyncHelpers.js",
    "byteConversionValues.js",
    "compareArray.js",
    "compareIterator.js",
    "dateConstants.js",
    "decimalToHexString.js",
    "detachArrayBuffer.js",
    "nans.js",
    "promiseHelper.js",
    "regExpUtils.js",
    "sta.js",
    "testTypedArray.js",
];
/// The flags of a test that is not a script run once in either mode.
const FLAGS: [&str; 4] = ["module", "noStrict", "raw", "CanBlockIsFalse"];
/// The program that imports the module of its argument with the reference engine, which wants the extension of a file.
const REFERENCE: &str = "require('module').registerHooks({
  resolve: (name, context, next) => next(name.endsWith('/harness') ? `${name}.ts` : name, context),
});
import(process.argv[1]).catch(() => process.exit(1));
";
/// The program that runs as scripts the files of its arguments: the harness of the suite and a test.
const ORIGINAL: &str = "globalThis.$DONE = (error) => { if (error) process.exit(1); };
process.on('unhandledRejection', () => process.exit(1));
for (const path of process.argv.slice(1)) {
  require('vm').runInThisContext(require('fs').readFileSync(path, 'utf8'));
}
";
/// The time zone of the tests, whose dates are not of one place.
const ZONE: (&str, &str) = ("TZ", "UTC");
/// The types that such names are tried with, in order: a test runs with values of one type for the most part.
const TRIED: [&str; 5] = ["unknown", "number", "string", "boolean", "bigint"];
/// The names that the suite gives to the index of an element, and to the array of a callback.
const INDEXES: [&str; 6] = ["i", "idx", "index", "j", "k", "length"];
const ARRAYS: [&str; 6] = ["O", "arr", "array", "obj", "object", "o"];

/// A test of the suite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    /// Its path under `test`, without the extension.
    pub name: String,
    /// Its text without the front matter.
    pub body: String,
    /// The files of the harness it asks for.
    pub includes: Vec<String>,
    /// The parts of the language that it names.
    pub features: Vec<String>,
    /// Its flags.
    pub flags: Vec<String>,
    /// Whether it has to fail.
    pub negative: bool,
}

impl Source for Test {
    fn name(&self) -> &str {
        &self.name
    }

    fn module(&self, harness: &str, types: &Types) -> String {
        rewrite(&self.body, harness, types)
    }

    fn ty(&self, name: &str, value: &str) -> String {
        match name {
            name if INDEXES.contains(&name) => "number".to_owned(),
            name if ARRAYS.contains(&name) => format!("readonly {value}[]"),
            _ => value.to_owned(),
        }
    }
}

/// The values of `key` in a front matter: `key: [a, b]`, or a line `- a` for each.
fn values(front: &str, key: &str) -> Vec<String> {
    let mut lines = front.lines().skip_while(|line| !line.strip_prefix(key).is_some_and(|rest| rest.starts_with(':')));
    let Some(first) = lines.next() else { return Vec::new() };
    let inline = first[key.len() + 1..].trim();
    if inline.is_empty() {
        let items = lines.map_while(|line| line.trim_start().strip_prefix("- "));
        return items.map(|item| item.trim().to_owned()).collect();
    }
    let items = inline.trim_matches(['[', ']']).split(',');
    items.map(|item| item.trim().to_owned()).filter(|item| !item.is_empty()).collect()
}

/// The test `name` with the text `text`; `None` if it has no front matter.
#[must_use]
pub fn parse(name: &str, text: &str) -> Option<Test> {
    let (before, rest) = text.split_once("/*---")?;
    let (front, after) = rest.split_once("---*/")?;
    Some(Test {
        name: name.to_owned(),
        body: format!("{before}{after}"),
        includes: values(front, "includes"),
        features: values(front, "features"),
        flags: values(front, "flags"),
        negative: front.lines().any(|line| line.starts_with("negative:")),
    })
}

/// The names of the members of the contracts in `dir`: the headings `` ### `Array.prototype.map` ``.
///
/// # Errors
///
/// A folder or a file that does not read.
pub fn members(dir: &Path) -> Result<BTreeSet<String>, String> {
    let mut members = BTreeSet::new();
    for entry in ctx(std::fs::read_dir(dir), dir.display())?.flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("api-")) {
            let text = ctx(std::fs::read_to_string(&path), path.display())?;
            let names = text.lines().filter_map(|line| line.strip_prefix("### `")?.strip_suffix('`'));
            members.extend(names.map(str::to_owned));
        }
    }
    Ok(members)
}

/// The features of the proposals in the `features.txt` of `suite`: those of the section before the standard ones.
fn proposals(suite: &Path) -> Result<BTreeSet<String>, String> {
    let path = suite.join("features.txt");
    let text = ctx(std::fs::read_to_string(&path), path.display())?;
    let proposed = text.lines().take_while(|line| !line.starts_with("## Standard"));
    let names = proposed.map(|line| line.split('#').next().unwrap_or_default().trim());
    Ok(names.filter(|name| !name.is_empty()).map(str::to_owned).collect())
}

/// The member that a test is of, by its folders: `built-ins/Array/prototype/map/length` is of `Array.prototype.map`.
/// Only the object for the tests of the object itself or of a symbol.
fn member(name: &str) -> String {
    let (area, path) = name.split_once('/').unwrap_or(("", name));
    let mut folders: Vec<&str> = path.split('/').collect();
    folders.pop();
    let object = folders.first().copied().unwrap_or_default();
    let depth = if folders.get(1) == Some(&"prototype") { 3 } else { 2 };
    // The other folders of `RegExp` are about the syntax.
    let is_member = |key: &str| match object {
        "TypedArrayConstructors" => false,
        "RegExp" => folders[1] == "prototype" || key == "escape",
        _ => !key.starts_with("Symbol."),
    };
    let own = folders.get(depth - 1).filter(|key| is_member(key));
    let member = if own.is_some() { folders[..depth].join(".") } else { object.to_owned() };
    // `intl402/Array` has the tests of the members of `Array` that depend on the locale.
    let is_global = matches!(object, "Array" | "BigInt" | "Date" | "Number" | "String" | "TypedArray");
    match (area, object) {
        ("intl402", "" | "Intl") => member.replacen("Intl.", "", 1).split('.').next().map_or_else(String::new, |own| {
            if own.is_empty() || own == "Intl" { "Intl".to_owned() } else { format!("Intl.{own}") }
        }),
        ("intl402", _) if !is_global => format!("Intl.{member}"),
        (_, "TypedArrayConstructors") => "TypedArray".to_owned(),
        _ => member,
    }
}

/// Whether some member of the contracts is of the object of `member`, or is it.
fn is_object_listed(members: &BTreeSet<String>, member: &str) -> bool {
    let of_intl = member.strip_prefix("Intl.").and_then(|rest| Some(5 + rest.find('.')?));
    let object = match of_intl {
        Some(end) => &member[..end],
        None if member.starts_with("Intl.") => member,
        None => member.split('.').next().unwrap_or(member),
    };
    let start = format!("{object}.");
    members.iter().any(|listed| listed == object || listed.starts_with(&start))
}

/// The tests under `suite` (the root of the pinned suite) of the objects of `members`, sorted by name.
///
/// # Errors
///
/// A file that does not read, and a test without front matter.
pub fn tests(suite: &Path, members: &BTreeSet<String>) -> Result<Vec<Test>, String> {
    let root = suite.join("test");
    let mut found = Vec::new();
    let mut folders = vec![root.join("built-ins"), root.join("intl402")];
    while let Some(folder) = folders.pop() {
        for entry in ctx(std::fs::read_dir(&folder), folder.display())?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().into_owned();
            let Some(name) = relative.strip_suffix(".js").filter(|name| !name.ends_with("_FIXTURE")) else { continue };
            if !is_object_listed(members, &member(name)) {
                continue;
            }
            let bytes = ctx(std::fs::read(&path), path.display())?;
            let text = String::from_utf8_lossy(&bytes);
            found.push(parse(name, &text).ok_or_else(|| format!("{relative}: no front matter"))?);
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// Why `test` is left out before any checker sees it.
fn left_out(test: &Test, members: &BTreeSet<String>) -> Option<String> {
    let member = member(&test.name);
    if member.contains('.') && !members.contains(&member) {
        return Some(format!("{member} is not in the contracts"));
    }
    if let Some(file) = test.includes.iter().find(|file| !HARNESS_FILES.contains(&file.as_str())) {
        return Some(format!("harness {file}"));
    }
    if test.negative {
        return Some("negative".to_owned());
    }
    if let Some(flag) = test.flags.iter().find(|flag| FLAGS.contains(&flag.as_str())) {
        return Some(format!("flag {flag}"));
    }
    unlisted(&test.body, members).map(|member| format!("{member} is not in the contracts"))
}

/// The tools that judge the tests of a selection.
#[derive(Debug)]
pub struct Tools {
    /// The official compiler.
    pub tsc: PathBuf,
    /// The reference engine.
    pub node: PathBuf,
}

impl Tools {
    /// Whether the reference engine passes the module at `path`, in a process of its own: a test may change a global.
    fn passes(&self, path: &Path) -> Result<bool, String> {
        let mut node = Command::new(&self.node);
        node.env(ZONE.0, ZONE.1).arg("--no-warnings").args(["-e", REFERENCE]).arg(path);
        bounded::passes(&mut node)
    }

    /// Why `test`, with its module at `path`, is left out by what the reference engine does with it.
    fn left_out(
        &self,
        suite: &Path,
        test: &Test,
        path: &Path,
        proposals: &BTreeSet<String>,
    ) -> Result<Option<String>, String> {
        if self.passes(path)? {
            return Ok(None);
        }
        if self.passes_original(suite, test)? {
            return Ok(Some("the rewrite changes it".to_owned()));
        }
        // The engine does not have what is only proposed, and neither does rt.
        Ok(test.features.iter().find(|name| proposals.contains(*name)).map(|name| format!("proposal {name}")))
    }

    /// Whether the reference engine passes `test` as the suite writes it.
    fn passes_original(&self, suite: &Path, test: &Test) -> Result<bool, String> {
        let harness = suite.join("harness");
        let files = ["assert.js", "sta.js"].into_iter().chain(test.includes.iter().map(String::as_str));
        let mut node = Command::new(&self.node);
        node.env(ZONE.0, ZONE.1).arg("--no-warnings").args(["-e", ORIGINAL]).args(files.map(|file| harness.join(file)));
        node.arg(suite.join("test").join(format!("{}.js", test.name)));
        bounded::passes(&mut node)
    }
}

/// The text of the test `name` as an entry of a program, whose harness is beside it.
fn module(suite: &Path, name: &str, types: &Types) -> Result<String, String> {
    let path = suite.join("test").join(format!("{name}.js"));
    let bytes = ctx(std::fs::read(&path), path.display())?;
    let test = parse(name, &String::from_utf8_lossy(&bytes)).ok_or("no front matter")?;
    Ok(rewrite(&test.body, "./harness", types))
}

/// Judges `tests`: which are kept, why the others are not, and those of them that a strict rule refuses.
///
/// # Errors
///
/// A file that cannot be written and a tool that does not run.
pub fn select(
    suite: &Path,
    tests: &[Test],
    members: &BTreeSet<String>,
    harness: &str,
    tools: &Tools,
    threads: usize,
) -> Result<(Vec<Judged>, Vec<Refused>), String> {
    let proposals = proposals(suite)?;
    let work = TempDir::new("test262")?;
    let project: &Path = &work;
    for (name, text) in rt_project::templates::NEW {
        write(&project.join(name), text)?;
    }
    write(&project.join("src").join(HARNESS), harness)?;
    let mut judged: Vec<Judged> = Vec::new();
    let mut candidates = Vec::new();
    for test in tests {
        match left_out(test, members) {
            Some(reason) => judged.push((test.name.clone(), Err(reason))),
            None => candidates.push(Candidate::new(test, project)?),
        }
    }
    let (accepted, others) = typed(candidates, project, &tools.tsc, &TRIED)?;
    judged.extend(others);
    let verdicts = each(accepted.len(), threads, |at| {
        let Candidate { test, types, .. } = &accepted[at];
        if let Some(rule) = strict_rule(&rewrite(&test.body, "./harness", types), harness) {
            return Ok(Some(rule));
        }
        tools.left_out(suite, test, &project.join(place(&test.name).0), &proposals)
    });
    let whys = verdicts.into_iter().collect::<Result<Vec<Option<String>>, String>>()?;
    let accepted = accepted.into_iter().zip(whys).map(|(one, why)| (one.test.name.clone(), one.types, why));
    let (kept, refused) = refused::split(accepted.collect());
    judged.extend(kept);
    judged.sort();
    Ok((judged, refused))
}

/// What the runs of the tests share.
struct Run<'a> {
    suite: &'a Path,
    harness: String,
    compiler: &'a (dyn Compiler + Sync),
    release: bool,
}

impl Run<'_> {
    /// Builds and runs a test; the error has the diagnostics if it does not compile, and what it wrote if it fails.
    fn test(&self, name: &str, types: &Types) -> Result<(), String> {
        let module = module(self.suite, name, types)?;
        let work = TempDir::new("test262-run")?;
        let row = work.join("row");
        write(&row.join(HARNESS), &self.harness)?;
        let main = row.join("main.ts");
        write(&main, &module)?;
        let program = self.compiler.build(&main, &work.join("out"), self.release)?;
        let output = ctx(bounded::output(bounded::on_one_core(&program).env(ZONE.0, ZONE.1)), program.display())?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!("{}: {}", output.status, String::from_utf8_lossy(&output.stderr).trim_end()))
    }
}

/// The options of the command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Write the selection.
    pub select: bool,
    /// Build with `--release`.
    pub release: bool,
    /// Only the tests whose name has this text.
    pub filter: String,
    /// Only the known failures whose cause has this text; every test with an empty one.
    pub cause: String,
}

/// The options of `command` in `args`.
///
/// # Errors
///
/// An option that the command does not have, or one without its text.
pub fn options(command: &str, args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--select" => options.select = true,
            "--release" => options.release = true,
            "--filter" => options.filter.clone_from(args.next().ok_or("--filter needs a text")?),
            // Only this suite has a table of known failures.
            "--cause" if command == "test262" => options.cause.clone_from(args.next().ok_or("--cause needs a text")?),
            _ => return Err(format!("{command}: unknown argument `{arg}`")),
        }
    }
    Ok(options)
}

/// The pinned suite under `root/target/tools/`, downloaded the first time.
///
/// # Errors
///
/// A download, checksum or extraction that fails.
pub fn pinned(root: &Path) -> Result<PathBuf, String> {
    extract_pinned(root, "test262", &[])
}

/// `test262 --select` in the repository `root`: writes the selection and the refused tests, and gives what to print.
///
/// # Errors
///
/// As [`tests`] and [`select`].
pub fn write_selection(root: &Path, suite: &Path, tools: &Tools, threads: usize) -> Result<String, String> {
    let folder = root.join(FOLDER);
    let members = members(&root.join(CONTRACTS))?;
    let harness = folder.join(HARNESS);
    let harness = ctx(std::fs::read_to_string(&harness), harness.display())?;
    let (judged, refused) = select(suite, &tests(suite, &members)?, &members, &harness, tools, threads)?;
    write(&folder.join("selection.tsv"), &selection(&judged))?;
    write(&folder.join(REFUSED), &table(&refused))?;
    let kept = judged.iter().filter(|(_, verdict)| verdict.is_ok()).count();
    Ok(format!("test262: {kept} of {} tests kept, {} refused by design\n", judged.len(), refused.len()))
}

/// What is wrong in the `results` of `tests`, with the names that each table has: a test of none that fails, and one of
/// a table that passes.
fn unexpected(
    tests: &[(String, Types)],
    results: &[Result<(), String>],
    tables: &[(&str, BTreeSet<&str>)],
) -> Vec<String> {
    let mut problems = Vec::new();
    for ((name, _), result) in tests.iter().zip(results) {
        let table = tables.iter().find(|(_, names)| names.contains(name.as_str()));
        match (result, table) {
            (Err(why), None) => problems.push(format!("{name} FAILED: {why}")),
            (Ok(()), Some((file, _))) => problems.push(format!("{name} passes and is in {file}")),
            _ => {}
        }
    }
    problems
}

/// Builds and runs the tests of `selection` that `failing` has with the cause of `options`, and gives what each of those
/// that still fail does.
fn of_cause(
    run: &Run<'_>,
    options: &Options,
    selection: &str,
    failing: &str,
    threads: usize,
) -> Result<String, String> {
    let known = failing.lines().filter_map(|line| line.split_once('\t'));
    let names: BTreeSet<&str> =
        known.filter(|(_, cause)| cause.contains(&options.cause)).map(|(name, _)| name).collect();
    let mut tests = kept(selection, &options.filter);
    tests.retain(|(name, _)| names.contains(name.as_str()));
    if tests.is_empty() {
        return Err(format!("test262: no known failure has `{}` in its cause", options.cause));
    }
    let results = each(tests.len(), threads, |at| run.test(&tests[at].0, &tests[at].1));
    let problems = unexpected(&tests, &results, &[]);
    let mut report = String::new();
    for problem in &problems {
        let _ = writeln!(report, "test262: {problem}");
    }
    let _ = writeln!(report, "test262: {} of {} known failures pass", tests.len() - problems.len(), tests.len());
    if problems.is_empty() { Ok(report) } else { Err(report) }
}

/// `test262` in the repository `root`: builds and runs the tests kept and gives what to print.
///
/// # Errors
///
/// The tests that fail and are in no table, those of a table that pass, a test that its strict rule no longer refuses, no
/// test with the text of the filter, and tables that do not read.
pub fn command(
    root: &Path,
    suite: &Path,
    options: &Options,
    compiler: &(dyn Compiler + Sync),
    threads: usize,
) -> Result<String, String> {
    let read = |name: &str| {
        let path = root.join(FOLDER).join(name);
        ctx(std::fs::read_to_string(&path), path.display())
    };
    let (selection, harness) = (read("selection.tsv")?, read(HARNESS)?);
    let (divergences, failing) = (read(DIVERGENCES)?, read(FAILING)?);
    let tables = [
        (DIVERGENCES, apart(&selection, DIVERGENCES, &divergences)?),
        (FAILING, apart(&selection, FAILING, &failing)?),
    ];
    let refused = listed(&read(REFUSED)?, &options.filter)?;
    let run = Run { suite, harness, compiler, release: options.release };
    if !options.cause.is_empty() {
        return of_cause(&run, options, &selection, &failing, threads);
    }
    let tests = kept(&selection, &options.filter);
    if tests.is_empty() && refused.is_empty() {
        return Err(format!("test262: no test kept has `{}` in its name", options.filter));
    }
    let results = each(tests.len(), threads, |at| run.test(&tests[at].0, &tests[at].1));
    let mut problems = unexpected(&tests, &results, &tables);
    let whys = each(refused.len(), threads, |at| {
        let Refused { name, rule, types } = &refused[at];
        changed(module(suite, name, types), rule, &run.harness)
    });
    let refusals = refused.iter().zip(whys);
    problems.extend(refusals.filter_map(|(test, why)| why.map(|why| format!("{}: {why}", test.name))));
    let mut report = String::new();
    for problem in &problems {
        let _ = writeln!(report, "test262: {problem}");
    }
    let passed = results.iter().filter(|result| result.is_ok()).count();
    let counts = tables.map(|(_, names)| tests.iter().filter(|(name, _)| names.contains(name.as_str())).count());
    let _ = writeln!(
        report,
        "test262: {passed} passed, {} failed; {} divergences, {} known failures, {} refused by design",
        problems.len(),
        counts[0],
        counts[1],
        refused.len()
    );
    if problems.is_empty() { Ok(report) } else { Err(report) }
}
