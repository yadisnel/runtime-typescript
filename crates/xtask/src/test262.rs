//! `cargo xtask test262` (019 FR-002): the conformance suite of ECMAScript over the members of the contracts of 019.
//!
//! With `--select` it reads the pinned suite, rewrites each test of a built-in of the contracts as a module of rt
//! ([`rewrite`]) and keeps the ones that the official compiler accepts, that use no construct outside the subset and
//! that say the same after the rewrite: the reference engine passes them, or it does not pass the original either,
//! which is a defect of the engine unless the test is of a proposal. The names go to `crates/rt-std-lang/test262/selection.tsv`, with
//! how many tests of each folder were left out and why. A test that the official compiler accepts and rt's checker
//! refuses with a type error stays: it is a defect of rt.
//!
//! Without it, it builds and runs the tests kept: each one ends with code 0 when it passes.

mod rewrite;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub use rewrite::{rewrite, unlisted};

use crate::ctx;
use crate::strict_suite::{Compiler, fetch_pinned};
use crate::temp::TempDir;
use crate::tsc_agree::{Finding, parse_tsc_output};

/// The folder of the selection and of the harness, under the repository.
pub const FOLDER: &str = "crates/rt-std-lang/test262";
/// The contracts whose members the tests are of.
const CONTRACTS: &str = "specs/019-language-core/contracts";
/// The harness with types, in [`FOLDER`].
const HARNESS: &str = "harness.ts";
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
/// The codes of the official compiler for a name whose type it cannot infer.
const NO_TYPE: [u32; 3] = [7005, 7006, 7034];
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

/// Where the module of a test goes in a project, and the path from it to the harness.
fn place(name: &str) -> (PathBuf, String) {
    let up = "../".repeat(name.matches('/').count());
    (PathBuf::from("src").join(format!("{name}.ts")), format!("{}harness", if up.is_empty() { "./" } else { &up }))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        ctx(std::fs::create_dir_all(folder), folder.display())?;
    }
    ctx(std::fs::write(path, text), path.display())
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
    /// The errors of the official compiler in each module of `project`, by its path under `src`.
    fn type_errors(&self, project: &Path) -> Result<BTreeMap<String, Vec<Finding>>, String> {
        let mut tsc = Command::new(&self.tsc);
        // Without the check of unused names, which says nothing of a test.
        tsc.current_dir(project).args(["-p", ".", "--pretty", "false", "--noEmit"]);
        tsc.args(["--noUnusedLocals", "false", "--noUnusedParameters", "false"]);
        let output = ctx(tsc.output(), self.tsc.display())?;
        let text = String::from_utf8_lossy(&output.stdout);
        let mut errors: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
        for finding in parse_tsc_output(&text) {
            errors.entry(finding.file.clone()).or_default().push(finding);
        }
        if errors.is_empty() && !output.status.success() {
            return Err(format!("{}: {text}{}", self.tsc.display(), String::from_utf8_lossy(&output.stderr)));
        }
        Ok(errors)
    }

    /// Whether the reference engine passes the module at `path`, in a process of its own: a test may change a global.
    fn passes(&self, path: &Path) -> Result<bool, String> {
        let mut node = Command::new(&self.node);
        node.env(ZONE.0, ZONE.1).arg("--no-warnings").args(["-e", REFERENCE]).arg(path);
        Ok(ctx(node.output(), self.node.display())?.status.success())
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
        Ok(ctx(node.output(), self.node.display())?.status.success())
    }
}

/// The first strict rule that rt's checker finds broken in `test`, written as [`Run::test`] builds it: the entry of a
/// program, which may wait at its top level.
fn strict_rule(test: &Test, types: &Types, harness: &str) -> Option<String> {
    let module = rewrite(&test.body, "./harness", types);
    let files = [rtc_types::File { name: "main.ts", text: &module }, rtc_types::File { name: HARNESS, text: harness }];
    let found = rtc_types::check(&files).diagnostics;
    found.iter().find(|d| d.file == 0 && d.code.starts_with("strict::")).map(|d| d.code.to_owned())
}

/// Calls `work` with each index under `count` from `threads` threads and gives the results in order.
fn each<T: Send>(count: usize, threads: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    if at >= count {
                        break;
                    }
                    let result = work(at);
                    done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(at, result);
                }
            });
        }
    });
    done.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner).into_values().collect()
}

/// The type of each name of a test that rt cannot infer.
pub type Types = Vec<(String, String)>;
/// A test with the types it is kept with, or why it is left out.
pub type Judged = (String, Result<Types, String>);

/// A test on its way through the checkers.
struct Candidate<'a> {
    test: &'a Test,
    text: String,
    types: Types,
    /// How many errors the official compiler finds in the test and the first one, with the types that give the fewest.
    fewest: Option<(usize, u32)>,
}

impl Candidate<'_> {
    /// The names whose type the official compiler does not infer.
    fn untyped(&self, errors: &[Finding]) -> BTreeSet<String> {
        let lines: Vec<&str> = self.text.lines().collect();
        let name = |finding: &Finding| {
            let line = lines.get(finding.line as usize - 1)?;
            let units: Vec<u16> = line.encode_utf16().skip(finding.column as usize - 1).collect();
            let rest = String::from_utf16_lossy(&units);
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
            (end > 0).then(|| rest[..end].to_owned())
        };
        errors.iter().filter(|error| NO_TYPE.contains(&error.code)).filter_map(name).collect()
    }

    /// The same test with the names `names` as values of the type `value`.
    fn with(&mut self, names: &BTreeSet<String>, value: &str, harness: &str) {
        let ty = |name: &str| match name {
            name if INDEXES.contains(&name) => "number".to_owned(),
            name if ARRAYS.contains(&name) => format!("readonly {value}[]"),
            _ => value.to_owned(),
        };
        self.types = names.iter().map(|name| (name.clone(), ty(name))).collect();
        self.text = rewrite(&self.test.body, harness, &self.types);
    }
}

/// Splits `candidates` in the ones that the official compiler accepts, with types if it needs them, and why it does not
/// accept the others.
fn typed<'a>(
    mut candidates: Vec<Candidate<'a>>,
    project: &Path,
    tools: &Tools,
) -> Result<(Vec<Candidate<'a>>, Vec<Judged>), String> {
    let (mut accepted, mut refused) = (Vec::new(), Vec::new());
    let mut names: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for round in 0..=TRIED.len() {
        let errors = tools.type_errors(project)?;
        let mut left = Vec::new();
        for mut candidate in candidates {
            let (path, harness) = place(&candidate.test.name);
            let path = project.join(path);
            let Some(errors) = errors.get(&format!("{}.ts", candidate.test.name)) else {
                accepted.push(candidate);
                continue;
            };
            let found = (errors.len(), errors[0].code);
            let fewest = candidate.fewest.filter(|(count, _)| *count <= errors.len()).unwrap_or(found);
            candidate.fewest = Some(fewest);
            let names = names.entry(&candidate.test.name).or_default();
            names.extend(candidate.untyped(errors));
            if let Some(value) = TRIED.get(round).filter(|_| !names.is_empty()) {
                candidate.with(names, value, &harness);
                write(&path, &candidate.text)?;
                left.push(candidate);
            } else {
                ctx(std::fs::remove_file(&path), path.display())?;
                refused.push((candidate.test.name.clone(), Err(format!("TS{}", fewest.1))));
            }
        }
        candidates = left;
    }
    Ok((accepted, refused))
}

/// Judges `tests`: which are kept, and why the others are not.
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
) -> Result<Vec<Judged>, String> {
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
        if let Some(reason) = left_out(test, members) {
            judged.push((test.name.clone(), Err(reason)));
            continue;
        }
        let (path, harness) = place(&test.name);
        let text = rewrite(&test.body, &harness, &[]);
        write(&project.join(path), &text)?;
        candidates.push(Candidate { test, text, types: Vec::new(), fewest: None });
    }
    let (accepted, refused) = typed(candidates, project, tools)?;
    judged.extend(refused);
    let verdicts = each(accepted.len(), threads, |at| {
        let Candidate { test, types, .. } = &accepted[at];
        if let Some(rule) = strict_rule(test, types, harness) {
            return Ok(Some(rule));
        }
        tools.left_out(suite, test, &project.join(place(&test.name).0), &proposals)
    });
    for (candidate, verdict) in accepted.into_iter().zip(verdicts) {
        let verdict: Result<Option<String>, String> = verdict;
        judged.push((candidate.test.name.clone(), verdict?.map_or(Ok(candidate.types), Err)));
    }
    judged.sort();
    Ok(judged)
}

/// The text of `selection.tsv`: a line for each test kept, its name and the types of its names (`val: number`), and for
/// each folder with others the line `<folder>/`, how many and the reasons with how many each, the most frequent first.
#[must_use]
pub fn selection(judged: &[Judged]) -> String {
    let mut folders: BTreeMap<&str, (String, BTreeMap<&str, usize>)> = BTreeMap::new();
    for (name, verdict) in judged {
        let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
        let (kept, reasons) = folders.entry(folder).or_default();
        match verdict {
            Ok(types) => {
                kept.push_str(name);
                for (at, (name, ty)) in types.iter().enumerate() {
                    let _ = write!(kept, "{}{name}: {ty}", if at == 0 { "\t" } else { ", " });
                }
                kept.push('\n');
            }
            Err(reason) => *reasons.entry(reason).or_default() += 1,
        }
    }
    let mut out = String::new();
    for (folder, (kept, reasons)) in folders {
        if !reasons.is_empty() {
            let mut reasons: Vec<(&str, usize)> = reasons.into_iter().collect();
            reasons.sort_by_key(|(reason, count)| (std::cmp::Reverse(*count), *reason));
            let total: usize = reasons.iter().map(|(_, count)| count).sum();
            let reasons: Vec<String> = reasons.iter().map(|(reason, count)| format!("{count} {reason}")).collect();
            let _ = writeln!(out, "{folder}/\t{total} left out\t{}", reasons.join(", "));
        }
        out.push_str(&kept);
    }
    out
}

/// The tests kept in the text of `selection.tsv` whose name has `filter`, with their types.
#[must_use]
pub fn kept(selection: &str, filter: &str) -> Vec<(String, Types)> {
    let test = |line: &str| {
        let (name, types) = line.split_once('\t').unwrap_or((line, ""));
        let types = types.split(", ").filter_map(|typed| typed.split_once(": "));
        let types = types.map(|(name, ty)| (name.to_owned(), ty.to_owned())).collect();
        (!name.ends_with('/') && name.contains(filter)).then(|| (name.to_owned(), types))
    };
    selection.lines().filter_map(test).collect()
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
        let path = self.suite.join("test").join(format!("{name}.js"));
        let bytes = ctx(std::fs::read(&path), path.display())?;
        let test = parse(name, &String::from_utf8_lossy(&bytes)).ok_or("no front matter")?;
        let work = TempDir::new("test262-run")?;
        let row = work.join("row");
        write(&row.join(HARNESS), &self.harness)?;
        let main = row.join("main.ts");
        write(&main, &rewrite(&test.body, "./harness", types))?;
        let program = self.compiler.build(&main, &work.join("out"), self.release)?;
        let output = ctx(Command::new(&program).env(ZONE.0, ZONE.1).output(), program.display())?;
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
}

/// The options in `args`.
///
/// # Errors
///
/// An option that the command does not have, or `--filter` without its text.
pub fn options(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--select" => options.select = true,
            "--release" => options.release = true,
            "--filter" => options.filter.clone_from(args.next().ok_or("--filter needs a text")?),
            _ => return Err(format!("test262: unknown argument `{arg}`")),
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
    let dir = root.join("target/tools/test262");
    let suite = dir.join("suite");
    if suite.join("test").is_dir() {
        return Ok(suite);
    }
    let archive = fetch_pinned(root, "test262", &dir)?;
    // It takes its name once it is whole.
    let part = dir.join(format!("part-{}", std::process::id()));
    ctx(std::fs::create_dir_all(&part), part.display())?;
    let mut tar = Command::new("tar");
    tar.arg("-xzf").arg(&archive).arg("-C").arg(&part).args(["--strip-components", "1"]);
    if !ctx(tar.status(), "tar")?.success() {
        return Err(format!("{archive} could not be extracted"));
    }
    ctx(std::fs::rename(&part, &suite), suite.display())?;
    Ok(suite)
}

/// `test262 --select` in the repository `root`: writes the selection and gives what to print.
///
/// # Errors
///
/// As [`tests`] and [`select`].
pub fn write_selection(root: &Path, suite: &Path, tools: &Tools, threads: usize) -> Result<String, String> {
    let folder = root.join(FOLDER);
    let members = members(&root.join(CONTRACTS))?;
    let harness = folder.join(HARNESS);
    let harness = ctx(std::fs::read_to_string(&harness), harness.display())?;
    let judged = select(suite, &tests(suite, &members)?, &members, &harness, tools, threads)?;
    write(&folder.join("selection.tsv"), &selection(&judged))?;
    let kept = judged.iter().filter(|(_, verdict)| verdict.is_ok()).count();
    Ok(format!("test262: {kept} of {} tests kept\n", judged.len()))
}

/// `test262` in the repository `root`: builds and runs the tests kept and gives what to print.
///
/// # Errors
///
/// The tests that fail, no test with the text of the filter, and a selection that does not read.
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
    let tests = kept(&selection, &options.filter);
    if tests.is_empty() {
        return Err(format!("test262: no test kept has `{}` in its name", options.filter));
    }
    let run = Run { suite, harness, compiler, release: options.release };
    let results = each(tests.len(), threads, |at| run.test(&tests[at].0, &tests[at].1));
    let mut report = String::new();
    for ((name, _), result) in tests.iter().zip(&results) {
        if let Err(why) = result {
            let _ = writeln!(report, "test262: {name} FAILED: {why}");
        }
    }
    let failed = results.iter().filter(|result| result.is_err()).count();
    let _ = writeln!(report, "test262: {} passed, {failed} failed", tests.len() - failed);
    if failed == 0 { Ok(report) } else { Err(report) }
}
