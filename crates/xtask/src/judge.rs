//! What the runners of the conformance suites share ([`crate::test262`] and [`crate::wpt`]): the types that a test of
//! JavaScript needs for the official compiler to accept it, and the text of a selection.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::ctx;
use crate::tsc_agree::{Finding, parse_tsc_output};

/// The tests kept that rt does not pass and why, beside the selection.
pub(crate) const DIVERGENCES: &str = "divergences.tsv";
/// The codes of the official compiler for a name whose type it cannot infer.
const NO_TYPE: [u32; 3] = [7005, 7006, 7034];

/// Where the module of a test goes in a project, and the path from it to the harness.
pub(crate) fn place(name: &str) -> (PathBuf, String) {
    let up = "../".repeat(name.matches('/').count());
    (PathBuf::from("src").join(format!("{name}.ts")), format!("{}harness", if up.is_empty() { "./" } else { &up }))
}

pub(crate) fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        ctx(std::fs::create_dir_all(folder), folder.display())?;
    }
    ctx(std::fs::write(path, text), path.display())
}

/// The codes of the official compiler for a text that it cannot parse.
const SYNTAX: std::ops::Range<u32> = 1000..2000;

/// The errors of a run of the official compiler in each module of `project`, by its path under `src`.
fn errors_of_run(exe: &Path, project: &Path) -> Result<BTreeMap<String, Vec<Finding>>, String> {
    let mut tsc = Command::new(exe);
    // Without the check of unused names, which says nothing of a test.
    tsc.current_dir(project).args(["-p", ".", "--pretty", "false", "--noEmit"]);
    tsc.args(["--noUnusedLocals", "false", "--noUnusedParameters", "false"]);
    let output = ctx(tsc.output(), exe.display())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut errors: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for finding in parse_tsc_output(&text) {
        errors.entry(finding.file.clone()).or_default().push(finding);
    }
    if errors.is_empty() && !output.status.success() {
        return Err(format!("{}: {text}{}", exe.display(), String::from_utf8_lossy(&output.stderr)));
    }
    Ok(errors)
}

/// The errors of the official compiler in each module of `project`, by its path under `src`. With one module that it cannot
/// parse it checks the types of none, so it runs again without the ones that have an error of syntax.
fn type_errors(exe: &Path, project: &Path) -> Result<BTreeMap<String, Vec<Finding>>, String> {
    let (mut all, mut set_aside) = (BTreeMap::new(), Vec::new());
    loop {
        let errors = errors_of_run(exe, project)?;
        let is_wrong = |findings: &Vec<Finding>| findings.iter().any(|finding| SYNTAX.contains(&finding.code));
        let wrong: Vec<String> =
            errors.iter().filter(|(_, found)| is_wrong(found)).map(|(file, _)| file.clone()).collect();
        let is_last = wrong.is_empty();
        for file in wrong {
            let path = project.join("src").join(file);
            let text = ctx(std::fs::read_to_string(&path), path.display())?;
            write(&path, "export {};\n")?;
            set_aside.push((path, text));
        }
        // The first errors of a module are those of its own text.
        for (file, found) in errors {
            all.entry(file).or_insert(found);
        }
        if is_last {
            break;
        }
    }
    for (path, text) in set_aside {
        write(&path, &text)?;
    }
    Ok(all)
}

/// Calls `work` with each index under `count` from `threads` threads and gives the results in order.
pub(crate) fn each<T: Send>(count: usize, threads: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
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

/// A test of a suite that can be written as a module of rt.
pub(crate) trait Source {
    /// Its name, a path without extension.
    fn name(&self) -> &str;
    /// Its module, with `harness` as the path of the harness in an import and the types of the names that have none.
    fn module(&self, harness: &str, types: &Types) -> String;
    /// The type of `name` when the others are values of the type `value`.
    fn ty(&self, name: &str, value: &str) -> String;
}

/// A test on its way through the checkers.
pub(crate) struct Candidate<'a, S> {
    pub(crate) test: &'a S,
    text: String,
    pub(crate) types: Types,
    /// How many errors the official compiler finds in the test and the first one, with the types that give the fewest.
    fewest: Option<(usize, u32)>,
}

impl<'a, S: Source> Candidate<'a, S> {
    /// `test`, whose module takes its place in `project`.
    pub(crate) fn new(test: &'a S, project: &Path) -> Result<Self, String> {
        let (path, harness) = place(test.name());
        let module = test.module(&harness, &Types::new());
        write(&project.join(path), &module)?;
        Ok(Self { test, text: module, types: Types::new(), fewest: None })
    }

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
        self.types = names.iter().map(|name| (name.clone(), self.test.ty(name, value))).collect();
        self.text = self.test.module(harness, &self.types);
    }
}

/// Splits `candidates` in the ones that the official compiler accepts, with types if it needs them, and why it does not
/// accept the others.
pub(crate) fn typed<'a, S: Source>(
    mut candidates: Vec<Candidate<'a, S>>,
    project: &Path,
    tsc: &Path,
    tried: &[&str],
) -> Result<(Vec<Candidate<'a, S>>, Vec<Judged>), String> {
    let (mut accepted, mut refused) = (Vec::new(), Vec::new());
    let mut names: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for round in 0..=tried.len() {
        let errors = type_errors(tsc, project)?;
        let mut left = Vec::new();
        for mut candidate in candidates {
            let (path, harness) = place(candidate.test.name());
            let path = project.join(path);
            let Some(errors) = errors.get(&format!("{}.ts", candidate.test.name())) else {
                accepted.push(candidate);
                continue;
            };
            let found = (errors.len(), errors[0].code);
            let fewest = candidate.fewest.filter(|(count, _)| *count <= errors.len()).unwrap_or(found);
            candidate.fewest = Some(fewest);
            let names = names.entry(candidate.test.name()).or_default();
            names.extend(candidate.untyped(errors));
            if let Some(value) = tried.get(round).filter(|_| !names.is_empty()) {
                candidate.with(names, value, &harness);
                write(&path, &candidate.text)?;
                left.push(candidate);
            } else {
                ctx(std::fs::remove_file(&path), path.display())?;
                refused.push((candidate.test.name().to_owned(), Err(format!("TS{}", fewest.1))));
            }
        }
        candidates = left;
    }
    Ok((accepted, refused))
}

/// The text of `types`: `val: number, other: string`.
pub(crate) fn typed_names(types: &Types) -> String {
    let names: Vec<String> = types.iter().map(|(name, ty)| format!("{name}: {ty}")).collect();
    names.join(", ")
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
                kept.push_str(format!("{name}\t{}", typed_names(types)).trim_end());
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

/// The tests that the text of `divergences.tsv` names, a line `<test>\t<reason>` for each one.
///
/// # Errors
///
/// A line without a reason or whose test is not in the text `selection` of `selection.tsv`.
pub fn diverging<'a>(selection: &str, divergences: &'a str) -> Result<BTreeSet<&'a str>, String> {
    let mut apart = BTreeSet::new();
    for line in divergences.lines() {
        let (name, reason) = line.split_once('\t').unwrap_or((line, ""));
        if reason.trim().is_empty() {
            return Err(format!("{DIVERGENCES}: {name} has no reason"));
        }
        apart.insert(name);
    }
    let found: BTreeSet<&str> = selection.lines().filter_map(|line| line.split('\t').next()).collect();
    match apart.iter().find(|name| !found.contains(**name)) {
        Some(absent) => Err(format!("{DIVERGENCES}: {absent} is not in the selection")),
        None => Ok(apart),
    }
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
