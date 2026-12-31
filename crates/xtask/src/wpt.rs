//! `cargo xtask wpt`: the Web Platform Tests of the interfaces, those that no browser page needs.
//!
//! With `--select` it reads the pinned suite and splits each `.any.js` file of [`FOLDERS`] in its tests ([`File`]). It
//! keeps the tests whose module of rt the official compiler accepts, that use no construct outside the subset and that
//! say the same after the rewrite, as [`crate::test262`] does with its own: the reference engine passes the module, or
//! it does not pass the original either, which is a defect of the engine. The names go to
//! `crates/rt-std-web/wpt/selection.tsv`, with how many tests of each file were left out and why. A test that the
//! official compiler accepts and rt's checker refuses with a type error stays: it is a defect of rt.
//!
//! Without it, it builds and runs a program for each file with the tests kept: it ends with code 0 when all pass, except
//! those of `divergences.tsv`, a line `<test>\t<reason>` for each one that rt does not pass on purpose. Each of them has
//! its own program, which has to fail: one that passes is no divergence any more. The tests that a strict rule refuses
//! are in `refused.tsv` with their rule, and each run checks that it still refuses them.

mod file;
mod refused;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

pub use file::{File, exported, is_whole, rewrite, scripts};
pub use refused::Refused;
use refused::{REFUSED, changed, listed, strict_rule, table};

use crate::ctx;
use crate::judge::{Candidate, Judged, Source, Types, each, kept, place, selection, typed, write};
use crate::strict_suite::{Compiler, extract_pinned};
use crate::temp::TempDir;
pub use crate::test262::{Options, Tools};

/// The folder of the selection and of the harness, under the repository.
pub const FOLDER: &str = "crates/rt-std-web/wpt";
/// The harness with types, in [`FOLDER`].
const HARNESS: &str = "harness.ts";
/// The tests kept that rt does not pass and why, in [`FOLDER`].
const DIVERGENCES: &str = "divergences.tsv";
/// The folders of the suite with tests of the contracts.
const FOLDERS: [&str; 17] = [
    "FileAPI",
    "WebCryptoAPI",
    "compression",
    "dom/abort",
    "dom/events",
    "encoding",
    "fetch/api/headers",
    "fetch/api/request",
    "fetch/api/response",
    "hr-time",
    "html/webappapis/atob",
    "streams",
    "url",
    "urlpattern",
    "user-timing",
    "webidl/ecmascript-binding/es-exceptions",
    "xhr/formdata",
];
/// What the files of those folders use from the others.
const SHARED: [&str; 3] = ["common", "fetch/api/resources/utils.js", "resources/testharness.js"];
/// The scripts that no program needs, by the end of their path: those that [`HARNESS`] stands for, and those of
/// `idl_test`, which is one of [`ABSENT`].
const PROVIDED: [&str; 10] = [
    "FileAPI/support/Blob.js",
    "common/sab.js",
    "streams/resources/recording-streams.js",
    "streams/resources/test-utils.js",
    "compression/resources/concatenate-stream.js",
    "resources/readable-stream-to-array.js",
    "compression/third_party/pako/pako_inflate.min.js",
    "common/subset-tests.js",
    "resources/WebIDLParser.js",
    "resources/idlharness.js",
];
/// The names of browsers and of `fetch` as a client, which the standard library of a server does not have or which ask
/// for the server of the suite.
const ABSENT: [&str; 22] = [
    "Atomics",
    "FileReader",
    "FileReaderSync",
    "GLOBAL",
    "MessageChannel",
    "ServiceWorkerGlobalScope",
    "WebAssembly",
    "Worker",
    "XMLHttpRequest",
    "createObjectURL",
    "document",
    "fetch",
    "garbageCollect",
    "idl_test",
    "importScripts",
    "location",
    "navigator",
    "postMessage",
    "revokeObjectURL",
    "runInParallel",
    "setup",
    "window",
];
/// The types that the names that rt cannot infer are tried with, in order.
const TRIED: [&str; 8] = [
    "unknown",
    "string",
    "number",
    "boolean",
    "ReadableStreamDefaultController<unknown>",
    "ReadableByteStreamController",
    "WritableStreamDefaultController",
    "TransformStreamDefaultController<unknown>",
];
/// The program that imports the module of its argument with the reference engine.
const REFERENCE: &str = "require('module').registerHooks({
  resolve: (name, context, next) => next(name.endsWith('/harness') ? `${name}.ts` : name, context),
});
import(process.argv[1]).catch(() => process.exit(1));
";
/// The program that runs as scripts the files of its arguments: `testharness.js`, the scripts of a file and a test.
const ORIGINAL: &str = "const run = (path) => require('vm').runInThisContext(require('fs').readFileSync(path, 'utf8'));
const [harness, ...files] = process.argv.slice(1);
globalThis.self = globalThis;
run(harness);
let ended = false;
add_completion_callback((tests, harness) => {
  ended = harness.status === 0 && tests.length > 0 && tests.every((test) => test.status === 0);
  process.exit(ended ? 0 : 1);
});
files.forEach(run);
process.on('exit', (code) => { if (!ended) process.exitCode = code || 1; });
";

/// A test of the suite: one of a file.
#[derive(Debug)]
struct Test<'a> {
    /// The path of its file and its place there: `url/url-origin.any/002`.
    name: String,
    file: &'a File,
    place: usize,
    exported: &'a BTreeSet<String>,
}

impl Source for Test<'_> {
    fn name(&self) -> &str {
        &self.name
    }

    fn module(&self, harness: &str, types: &Types) -> String {
        rewrite(&self.file.part(&[self.place]), harness, self.exported, types)
    }

    fn ty(&self, name: &str, value: &str) -> String {
        let is_controller = matches!(name, "c" | "controller");
        let known = match name {
            "reader" => "ReadableStreamDefaultReader<unknown>",
            "writer" => "WritableStreamDefaultWriter<unknown>",
            "signal" => "AbortSignal",
            "e" | "ev" | "event" | "evt" if !value.contains("Controller") => "Event",
            name if name.starts_with("resolve") => "(value?: unknown) => void",
            name if name.starts_with("reject") => "(reason?: unknown) => void",
            _ if is_controller == value.contains("Controller") => value,
            _ => "unknown",
        };
        known.to_owned()
    }
}

/// The path in the suite of `script`, which a file of `folder` asks for.
fn script_path(folder: &str, script: &str) -> String {
    let mut parts: Vec<&str> = if script.starts_with('/') { Vec::new() } else { folder.split('/').collect() };
    for part in script.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

fn read(path: &Path) -> Result<String, String> {
    let bytes = ctx(std::fs::read(path), path.display())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The scripts of the file `name`, whose text is `text`, by their paths in the suite.
fn scripts_of(name: &str, text: &str) -> Vec<String> {
    let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
    scripts(text).into_iter().map(|script| script_path(folder, script)).collect()
}

/// The file `name` of `suite`, without the scripts of [`PROVIDED`].
///
/// # Errors
///
/// A file or a script that does not read.
pub fn file(suite: &Path, name: &str) -> Result<File, String> {
    let text = read(&suite.join(format!("{name}.js")))?;
    let scripts = scripts_of(name, &text);
    let others = scripts.iter().filter(|script| !PROVIDED.iter().any(|own| script.ends_with(own)));
    let others: Vec<String> = others.map(|script| read(&suite.join(script))).collect::<Result<_, _>>()?;
    Ok(File::new(name, &others, &text))
}

/// The names of the `.any.js` files of `suite` in the folders of the contracts, without the ones of proposals, sorted.
///
/// # Errors
///
/// A folder that does not read.
pub fn names(suite: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut folders: Vec<PathBuf> = FOLDERS.iter().map(|folder| suite.join(folder)).collect();
    while let Some(folder) = folders.pop() {
        for entry in ctx(std::fs::read_dir(&folder), folder.display())?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let relative = path.strip_prefix(suite).unwrap_or(&path).to_string_lossy().into_owned();
            let name = relative.strip_suffix(".any.js").filter(|name| !name.contains(".tentative"));
            found.extend(name.map(|name| format!("{name}.any")));
        }
    }
    found.sort();
    Ok(found)
}

/// Why `test` is left out before any checker sees it.
fn left_out(test: &Test<'_>) -> Option<String> {
    let script = test.file.part(&[test.place]);
    if !is_whole(&script) {
        return Some("not whole".to_owned());
    }
    let words = file::words(&script);
    ABSENT.iter().find(|name| words.contains(**name)).map(|name| format!("uses {name}"))
}

/// Whether the reference engine ends well with `program` and `files`.
fn passes(node: &Path, program: &str, files: &[PathBuf]) -> Result<bool, String> {
    let mut command = Command::new(node);
    command.env("TZ", "UTC").arg("--no-warnings").args(["-e", program]).args(files);
    Ok(ctx(command.output(), node.display())?.status.success())
}

/// Why `test`, with its module at `module`, is left out by what the reference engine does with it.
fn refused(suite: &Path, test: &Test<'_>, module: &Path, node: &Path) -> Result<Option<String>, String> {
    if passes(node, REFERENCE, &[module.to_path_buf()])? {
        return Ok(None);
    }
    let whole = read(&suite.join(format!("{}.js", test.file.name)))?;
    let original = module.with_extension("original.js");
    write(&original, &test.file.own_part(test.place))?;
    let mut files = vec![suite.join("resources/testharness.js")];
    files.extend(scripts_of(&test.file.name, &whole).iter().map(|script| suite.join(script)));
    files.push(original);
    Ok(passes(node, ORIGINAL, &files)?.then(|| "the rewrite changes it".to_owned()))
}

/// Judges the tests of `files`: which are kept, why the others are not, and those of them that a strict rule refuses.
///
/// # Errors
///
/// A file that cannot be written and a tool that does not run.
pub fn select(
    suite: &Path,
    files: &[File],
    harness: &str,
    tools: &Tools,
    threads: usize,
) -> Result<(Vec<Judged>, Vec<Refused>), String> {
    let exported = exported(harness);
    let work = TempDir::new("wpt")?;
    let project: &Path = &work;
    for (name, text) in rt_project::templates::NEW {
        write(&project.join(name), text)?;
    }
    write(&project.join("src").join(HARNESS), harness)?;
    let of_file = |file| (0..File::count(file)).map(move |place| (file, place));
    let tests = files.iter().flat_map(of_file).map(|(file, place)| {
        let name = format!("{}/{place:03}", file.name);
        Test { name, file, place, exported: &exported }
    });
    let tests: Vec<Test<'_>> = tests.collect();
    let mut judged: Vec<Judged> = Vec::new();
    let mut candidates = Vec::new();
    for test in &tests {
        match left_out(test) {
            Some(reason) => judged.push((test.name.clone(), Err(reason))),
            None => candidates.push(Candidate::new(test, project)?),
        }
    }
    let (accepted, others) = typed(candidates, project, &tools.tsc, &TRIED)?;
    judged.extend(others);
    let verdicts = each(accepted.len(), threads, |at| {
        let Candidate { test, types, .. } = &accepted[at];
        match strict_rule(&test.module("./harness", types), harness) {
            Some(rule) => Ok(Some(rule)),
            None => refused(suite, test, &project.join(place(&test.name).0), &tools.node),
        }
    });
    let mut refused = Vec::new();
    for (candidate, verdict) in accepted.into_iter().zip(verdicts) {
        let verdict: Result<Option<String>, String> = verdict;
        let (name, verdict, types) = (candidate.test.name.clone(), verdict?, candidate.types);
        if let Some(rule) = verdict.as_ref().filter(|why| why.starts_with("strict::")) {
            refused.push(Refused { name: name.clone(), rule: rule.clone(), types: types.clone() });
        }
        judged.push((name, verdict.map_or(Ok(types), Err)));
    }
    judged.sort();
    refused.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((judged, refused))
}

/// The tests of a file that go in one program: those whose names take the same types.
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    /// The path of the file.
    pub file: String,
    /// The places of the tests.
    pub places: Vec<usize>,
    /// The types of the names.
    pub types: Types,
}

/// The programs for the tests kept in the text of `selection.tsv` whose name has `filter`.
#[must_use]
pub fn groups(selection: &str, filter: &str) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (name, types) in kept(selection, filter) {
        let Some((file, place)) = name.rsplit_once('/').and_then(|(file, at)| Some((file, at.parse().ok()?))) else {
            continue;
        };
        match groups.iter_mut().find(|group| group.file == file && group.types == types) {
            Some(group) => group.places.push(place),
            None => groups.push(Group { file: file.to_owned(), places: vec![place], types }),
        }
    }
    groups
}

/// The programs for the tests kept in the text of `selection.tsv` whose name has `filter`, and one for each of those that
/// the text of `divergences.tsv` has.
///
/// # Errors
///
/// A line of `divergences` without a reason or whose test is not kept.
pub fn split(selection: &str, divergences: &str, filter: &str) -> Result<(Vec<Group>, Vec<Group>), String> {
    let mut apart = BTreeSet::new();
    for line in divergences.lines() {
        let (name, reason) = line.split_once('\t').unwrap_or((line, ""));
        if reason.trim().is_empty() {
            return Err(format!("{DIVERGENCES}: {name} has no reason"));
        }
        apart.insert(name);
    }
    let name = |line: &str| line.split('\t').next().unwrap_or_default().to_owned();
    let (diverge, together): (Vec<&str>, Vec<&str>) =
        selection.lines().partition(|line| apart.contains(name(line).as_str()));
    let found: BTreeSet<String> = diverge.iter().map(|line| name(line)).collect();
    if let Some(absent) = apart.iter().find(|name| !found.contains(**name)) {
        return Err(format!("{DIVERGENCES}: {absent} is not in the selection"));
    }
    let diverge = diverge.iter().flat_map(|line| groups(line, filter)).collect();
    Ok((groups(&together.join("\n"), filter), diverge))
}

/// The module of `group`, whose harness is beside it.
///
/// # Errors
///
/// A file that does not read, and a test that it does not have.
pub fn module(suite: &Path, group: &Group, harness: &str) -> Result<String, String> {
    let file = file(suite, &group.file)?;
    if let Some(place) = group.places.iter().find(|place| **place >= file.count()) {
        return Err(format!("{}: no test {place}", group.file));
    }
    Ok(rewrite(&file.part(&group.places), "./harness", &exported(harness), &group.types))
}

/// Builds and runs the module of `group`; the error has the diagnostics if it does not compile, and what it wrote if it
/// fails.
fn run(
    suite: &Path,
    group: &Group,
    harness: &str,
    compiler: &(dyn Compiler + Sync),
    release: bool,
) -> Result<(), String> {
    let work = TempDir::new("wpt-run")?;
    let row = work.join("row");
    write(&row.join(HARNESS), harness)?;
    let main = row.join("main.ts");
    write(&main, &module(suite, group, harness)?)?;
    let program = compiler.build(&main, &work.join("out"), release)?;
    let output = ctx(Command::new(&program).env("TZ", "UTC").output(), program.display())?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("{}: {}", output.status, String::from_utf8_lossy(&output.stderr).trim_end()))
}

/// The pinned suite under `root/target/tools/`, downloaded the first time.
///
/// # Errors
///
/// A download, checksum or extraction that fails.
pub fn pinned(root: &Path) -> Result<PathBuf, String> {
    extract_pinned(root, "wpt", &[&FOLDERS[..], &SHARED[..]].concat())
}

/// `wpt --select` in the repository `root`: writes the selection and the refused tests, and gives what to print.
///
/// # Errors
///
/// As [`names`], [`file`] and [`select`].
pub fn write_selection(root: &Path, suite: &Path, tools: &Tools, threads: usize) -> Result<String, String> {
    let folder = root.join(FOLDER);
    let harness = read(&folder.join(HARNESS))?;
    let files: Vec<File> = names(suite)?.iter().map(|name| file(suite, name)).collect::<Result<_, _>>()?;
    let (judged, refused) = select(suite, &files, &harness, tools, threads)?;
    write(&folder.join("selection.tsv"), &selection(&judged))?;
    write(&folder.join(REFUSED), &table(&refused))?;
    let kept = judged.iter().filter(|(_, verdict)| verdict.is_ok()).count();
    Ok(format!("wpt: {kept} of {} tests kept, {} refused by design\n", judged.len(), refused.len()))
}

/// A line for each test of `refused` that its rule does not refuse any more.
fn no_longer_refused(suite: &Path, refused: &[(Group, String)], harness: &str, threads: usize) -> Vec<String> {
    let whys = each(refused.len(), threads, |at| changed(suite, &refused[at].0, &refused[at].1, harness));
    let line = |((group, _), why): (&(Group, String), Option<String>)| {
        why.map(|why| format!("wpt: {}/{:03}: {why}\n", group.file, group.places[0]))
    };
    refused.iter().zip(whys).filter_map(line).collect()
}

/// `wpt` in the repository `root`: builds and runs the tests kept and gives what to print.
///
/// # Errors
///
/// The files with a test that fails, a divergence that passes, a test that its strict rule no longer refuses, no test
/// with the text of the filter, and tables that do not read.
pub fn command(
    root: &Path,
    suite: &Path,
    options: &Options,
    compiler: &(dyn Compiler + Sync),
    threads: usize,
) -> Result<String, String> {
    let folder = root.join(FOLDER);
    let (selection, harness) = (read(&folder.join("selection.tsv"))?, read(&folder.join(HARNESS))?);
    let (groups, diverge) = split(&selection, &read(&folder.join(DIVERGENCES))?, &options.filter)?;
    let refused = listed(&read(&folder.join(REFUSED))?, &options.filter)?;
    if groups.is_empty() && diverge.is_empty() && refused.is_empty() {
        return Err(format!("wpt: no test kept has `{}` in its name", options.filter));
    }
    let run_all = |groups: &[Group]| {
        each(groups.len(), threads, |at| run(suite, &groups[at], &harness, compiler, options.release))
    };
    let results = run_all(&groups);
    let (mut report, mut failed) = (String::new(), 0);
    for (group, result) in groups.iter().zip(&results) {
        if let Err(why) = result {
            failed += 1;
            let _ = writeln!(report, "wpt: {} FAILED: {why}", group.file);
        }
    }
    let passed = groups.len() - failed;
    for (group, _) in diverge.iter().zip(run_all(&diverge)).filter(|(_, result)| result.is_ok()) {
        failed += 1;
        let _ = writeln!(report, "wpt: {}/{:03} passes and is in {DIVERGENCES}", group.file, group.places[0]);
    }
    for line in no_longer_refused(suite, &refused, &harness, threads) {
        failed += 1;
        report.push_str(&line);
    }
    let tests: usize = groups.iter().map(|group| group.places.len()).sum();
    let (diverge, refused) = (diverge.len(), refused.len());
    let _ = writeln!(
        report,
        "wpt: {passed} programs passed, {failed} failed, with {tests} tests; {diverge} divergences, {refused} refused by design"
    );
    if failed == 0 { Ok(report) } else { Err(report) }
}
