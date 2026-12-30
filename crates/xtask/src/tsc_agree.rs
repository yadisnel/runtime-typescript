//! `cargo xtask tsc-agree`: runs rt's type checker and the pinned official compiler on the rt
//! corpus and on the selected conformance tests of the official repository, and fails when rt accepts a program the
//! official compiler rejects or when the error positions differ.
//!
//! A case is one test: its files and the harness options of its first lines (`// @strict: true`,
//! `// @filename: a.ts`). Both checkers report findings, a file with a line and a column; the comparison looks at
//! the positions, since rt names a family of errors where the official compiler has several numbers
//! (`contracts/type-codes.md`).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_syntax::source_map::LineIndex;

/// One test: its files, in order, and its harness options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    /// The test's name: the path of its file under the corpus, without the extension.
    pub name: String,
    /// The files, as a name and a text.
    pub files: Vec<(String, String)>,
    /// The harness options other than `filename`, as a lower-case key and a value.
    pub options: Vec<(String, String)>,
}

/// One error of a checker: where it is and the official number it has or corresponds to.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// The file, relative to the project's `src`.
    pub file: String,
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1, in UTF-16 units as the official compiler counts.
    pub column: u32,
    /// The official error number.
    pub code: u32,
}

/// How rt's findings on a case compare with the official ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Both accept, or both reject at the same positions.
    Agree,
    /// The official compiler rejects the program and rt accepts it.
    FalseAcceptance,
    /// Both reject, or rt rejects alone, at other positions.
    Positions,
}

/// The two corpora of the agreement check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corpus {
    /// rt's own programs under `crates/rtc-tests/types`: every position agrees.
    Rt,
    /// The selected official conformance tests: positions agree on 99 % of them.
    Conformance,
}

/// The harness option that starts a new file.
const FILENAME: &str = "filename";

/// Splits the text of a harness test into its files and options: `// @key: value` lines set an option, and
/// `// @filename: name` starts a file. A test without file names is one file, named after the test.
#[must_use]
pub fn split_harness(name: &str, text: &str) -> Case {
    let mut options = Vec::new();
    let mut files: Vec<(String, String)> = Vec::new();
    let mut current = String::new();
    for line in text.split_inclusive('\n') {
        match harness_option(line) {
            Some((key, value)) if key == FILENAME => {
                if let Some(last) = files.last_mut() {
                    last.1 = std::mem::take(&mut current);
                }
                files.push((value, String::new()));
            }
            Some(option) => options.push(option),
            None => current.push_str(line),
        }
    }
    match files.last_mut() {
        Some(last) => last.1 = current,
        None => files.push((format!("{}.ts", name.rsplit('/').next().unwrap_or(name)), current)),
    }
    Case { name: name.to_owned(), files, options }
}

/// The key, in lower case, and the value of a `// @key: value` line.
fn harness_option(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("//")?.trim_start().strip_prefix('@')?;
    let (key, value) = rest.split_once(':')?;
    let key = key.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some((key.to_ascii_lowercase(), value.trim().to_owned()))
}

/// The findings in the output of `tsc -p`: lines `src/<file>(<line>,<column>): error TS<number>: <message>`. Other
/// lines, which continue a message or sum up, are left out.
#[must_use]
pub fn parse_tsc_output(output: &str) -> Vec<Finding> {
    output.lines().filter_map(tsc_finding).collect()
}

fn tsc_finding(line: &str) -> Option<Finding> {
    let (place, rest) = line.split_once("): error TS")?;
    let (path, position) = place.rsplit_once('(')?;
    let (line_number, column) = position.split_once(',')?;
    let code = rest.split(':').next()?;
    Some(Finding {
        file: path.strip_prefix("src/").unwrap_or(path).to_owned(),
        line: line_number.parse().ok()?,
        column: column.parse().ok()?,
        code: code.parse().ok()?,
    })
}

/// Compares the findings of rt with the official ones by position.
#[must_use]
pub fn compare(official: &[Finding], rt: &[Finding]) -> Outcome {
    let places = |findings: &[Finding]| -> BTreeSet<(String, u32, u32)> {
        findings.iter().map(|f| (f.file.clone(), f.line, f.column)).collect()
    };
    if !official.is_empty() && rt.is_empty() {
        return Outcome::FalseAcceptance;
    }
    if places(official) == places(rt) { Outcome::Agree } else { Outcome::Positions }
}

/// How the checkers disagree on one case: the findings only one of them has, by position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    /// The verdict.
    pub outcome: Outcome,
    /// The official findings at places where rt has none, sorted.
    pub missing: Vec<Finding>,
    /// rt's findings at places where the official compiler has none, sorted.
    pub extra: Vec<Finding>,
}

/// [`compare`], with the findings that make the difference.
#[must_use]
pub fn differences(official: &[Finding], rt: &[Finding]) -> Comparison {
    let only = |mine: &[Finding], theirs: &[Finding]| -> Vec<Finding> {
        let same = |a: &Finding, b: &Finding| (&a.file, a.line, a.column) == (&b.file, b.line, b.column);
        let kept = mine.iter().filter(|m| !theirs.iter().any(|t| same(m, t))).cloned();
        kept.collect::<BTreeSet<_>>().into_iter().collect()
    };
    Comparison { outcome: compare(official, rt), missing: only(official, rt), extra: only(rt, official) }
}

/// The report of a run: a line per case the checkers disagree on, with its verdict (`accepted` or `positions`), its
/// name, the official findings rt lacks and the findings only rt has, separated by tabs.
#[must_use]
pub fn report_tsv(results: &[(String, Comparison)]) -> String {
    let shown = |findings: &[Finding]| -> String {
        let all: Vec<String> =
            findings.iter().map(|f| format!("{}:{}:{} TS{}", f.file, f.line, f.column, f.code)).collect();
        all.join(", ")
    };
    let mut out = String::new();
    for (name, c) in results {
        let verdict = match c.outcome {
            Outcome::Agree => continue,
            Outcome::FalseAcceptance => "accepted",
            Outcome::Positions => "positions",
        };
        let _ = writeln!(out, "{verdict}\t{name}\t{}\t{}", shown(&c.missing), shown(&c.extra));
    }
    out
}

/// The text of a program's `.expected` file: a finding per line, `line:column TS<number>`, with the file's name
/// before it when the program has several files.
#[must_use]
pub fn expected_text(case: &Case, findings: &[Finding]) -> String {
    let single = case.files.len() == 1;
    let mut out = String::new();
    for f in findings.iter().collect::<BTreeSet<_>>() {
        let file = if single { String::new() } else { format!("{}:", f.file) };
        let _ = writeln!(out, "{file}{}:{} TS{}", f.line, f.column, f.code);
    }
    out
}

/// Words that name a construct outside the subset (`contracts/strict-rules.md`, "Rejected"), and ambient
/// declarations, which rt projects do not write.
const REJECTED_WORDS: &[&str] = &[
    "any",
    "var",
    "namespace",
    "declare",
    "eval",
    "arguments",
    "delete",
    "require",
    "Proxy",
    "Reflect",
    "__proto__",
    "prototype",
    "setPrototypeOf",
    "defineProperty",
];

/// Whether `case` is inside the subset: `Ok` to keep it, or the reason to leave it out. Both checkers run
/// with rt's `tsconfig.json`, so the harness options change neither and are not judged. The checks are conservative:
/// a case is left out when a word or a shape of a rejected construct appears outside strings and comments.
///
/// # Errors
///
/// The first reason, in the order: a file kind, a syntax error, a construct.
pub fn select(case: &Case) -> Result<(), String> {
    for (name, text) in &case.files {
        // `.tsx` tests use React's JSX; rt's JSX is rt:ui's.
        let is_ts = name.rsplit('.').next().is_some_and(|e| e == "ts" || e == "mts") && !name.ends_with(".d.ts");
        if !is_ts {
            return Err(format!("file {name}"));
        }
        if !parse_file(text.as_bytes(), FileKind::Ts).diagnostics.is_empty() {
            return Err(format!("syntax {name}"));
        }
        // `/// <reference …/>` and its kin name files and libraries outside the project.
        if text.lines().any(|line| line.trim_start().starts_with("///") && line.contains('<')) {
            return Err("construct triple-slash directive".to_owned());
        }
        if let Some(construct) = rejected_construct(&tokens(text)) {
            return Err(format!("construct {construct}"));
        }
    }
    Ok(())
}

/// The first rejected construct among `tokens`.
fn rejected_construct(tokens: &[&str]) -> Option<&'static str> {
    for (i, token) in tokens.iter().enumerate() {
        let next = |k: usize| tokens.get(i + k).copied().unwrap_or("");
        if let Some(word) = REJECTED_WORDS.iter().find(|w| *w == token) {
            return Some(word);
        }
        match *token {
            // `with (o) {}`; `with` of import attributes is followed by `{`.
            "with" if next(1) == "(" => return Some("with"),
            // `module "m" {}` or `module M {}`.
            "module" if next(2) == "{" => return Some("namespace"),
            "new" if next(1) == "Function" => return Some("Function constructor"),
            "Object" if next(1) == "." && next(2) == "assign" => return Some("Object.assign"),
            "[" if is_word(next(1)) && next(2) == ":" => return Some("index signature"),
            "Record" if next(1) == "<" && matches!(next(2), "string" | "number" | "symbol") => {
                return Some("index signature");
            }
            _ => {}
        }
    }
    None
}

fn is_word(token: &str) -> bool {
    token.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$')
}

/// The words and punctuation of `text` outside comments, strings and templates.
fn tokens(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &text[i..];
        let skip = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else if let Some(quote @ (b'"' | b'\'' | b'`')) = bytes.get(i).copied() {
            quoted_length(&bytes[i..], quote)
        } else if bytes[i].is_ascii_whitespace() {
            1
        } else {
            let word = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
            let length = if word > 0 { word } else { rest.chars().next().map_or(1, char::len_utf8) };
            out.push(&rest[..length]);
            length
        };
        i += skip;
    }
    out
}

/// The length of the string or template that starts `bytes`, its quotes included, or the rest when it is not closed.
fn quoted_length(bytes: &[u8], quote: u8) -> usize {
    let mut i = 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b if b == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// The text of `selection.tsv`: one line per case, sorted by name, `kept` or `excluded: <reason>`.
#[must_use]
pub fn selection_tsv(rows: &[(String, Result<(), String>)]) -> String {
    let mut sorted: Vec<&(String, Result<(), String>)> = rows.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = String::new();
    for (name, verdict) in sorted {
        let line = match verdict {
            Ok(()) => format!("{name}\tkept\n"),
            Err(reason) => format!("{name}\texcluded: {reason}\n"),
        };
        out.push_str(&line);
    }
    out
}

/// The share of conformance cases whose positions may differ, in per mille (agreement on 99 %).
const CONFORMANCE_DIFFERENCES_PER_MILLE: usize = 10;

/// The tests with a row in `known-differences.md`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    /// Those whose positions differ by a decision of rt: they do not count.
    pub decided: BTreeSet<String>,
    /// Those that a defect of the checker leaves at other positions: they count.
    pub open: BTreeSet<String>,
}

/// The verdict on one corpus: no false acceptance anywhere and, besides the differences decided in `known`,
/// none of position on the rt corpus and at most 1 % on the conformance corpus, each with its row. A row whose
/// test agrees fails too.
///
/// # Errors
///
/// A report that names the failing cases.
pub fn evaluate(corpus: Corpus, results: &[(String, Outcome)], known: &Known) -> Result<String, String> {
    let named = |wanted: Outcome| -> Vec<&str> {
        results.iter().filter(|(_, o)| *o == wanted).map(|(name, _)| name.as_str()).collect()
    };
    let accepted = named(Outcome::FalseAcceptance);
    let differing: Vec<&str> =
        named(Outcome::Positions).into_iter().filter(|name| !known.decided.contains(*name)).collect();
    let rowless: Vec<&str> = match corpus {
        Corpus::Rt => Vec::new(),
        Corpus::Conformance => differing.iter().copied().filter(|name| !known.open.contains(*name)).collect(),
    };
    let mut spent = named(Outcome::Agree);
    spent.retain(|name| known.decided.contains(*name) || known.open.contains(*name));
    let total = results.len();
    let mut report = format!(
        "{corpus:?}: {total} cases, {} false acceptances, {} position differences\n",
        accepted.len(),
        differing.len()
    );
    let too_many = match corpus {
        Corpus::Rt => !differing.is_empty(),
        Corpus::Conformance => differing.len() * 1000 > total * CONFORMANCE_DIFFERENCES_PER_MILLE,
    };
    if accepted.is_empty() && rowless.is_empty() && spent.is_empty() && !too_many {
        return Ok(report);
    }
    for name in &accepted {
        let _ = writeln!(report, "false acceptance: {name}");
    }
    for name in &rowless {
        let _ = writeln!(report, "no row in known-differences.md: {name}");
    }
    for name in &spent {
        let _ = writeln!(report, "a row for a case that agrees: {name}");
    }
    if too_many {
        let _ = writeln!(report, "positions differ on {} of {total} cases", differing.len());
        for name in &differing {
            let _ = writeln!(report, "positions differ: {name}");
        }
    }
    Err(report)
}

/// The pinned official compiler, run as `tsc -p <project> --noEmit` on a project made from the files `rt new` writes
/// (`contracts/project-config.md`) with the case's files under `src`.
pub struct Tsc {
    /// The `tsc` executable.
    pub exe: PathBuf,
}

impl Tsc {
    /// The official findings on `case`, its project made in `work`.
    ///
    /// # Errors
    ///
    /// A project that cannot be written, a compiler that cannot run, or one that fails with no finding (an error of
    /// the configuration).
    pub fn findings(&self, case: &Case, work: &Path) -> Result<Vec<Finding>, String> {
        let project = work.join("project");
        let write = |path: &Path, text: &str| -> Result<(), String> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
        };
        for (name, text) in rt_project::templates::NEW {
            write(&project.join(name), text)?;
        }
        for (name, text) in &case.files {
            write(&project_path(&project, name), text)?;
        }
        // The compiler names files relative to its folder; through a link (`/var` on macOS) the names would climb out.
        let project = project.canonicalize().map_err(|e| format!("{}: {e}", project.display()))?;
        let output = Command::new(&self.exe)
            .arg("-p")
            .arg(&project)
            .arg("--noEmit")
            .current_dir(&project)
            .output()
            .map_err(|e| format!("{}: {e}", self.exe.display()))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let findings = parse_tsc_output(&text);
        if !output.status.success() && findings.is_empty() {
            return Err(format!("{}: {text}{}", case.name, String::from_utf8_lossy(&output.stderr)));
        }
        Ok(findings)
    }
}

/// The folders of the official repository whose tests make the conformance corpus.
const CONFORMANCE_FOLDERS: [&str; 2] = ["tests/cases/conformance", "tests/cases/compiler"];

/// The cases of the conformance corpus in `repo`, an extraction of the official repository: every `.ts` and `.tsx`
/// file under [`CONFORMANCE_FOLDERS`], named by its path under `tests/cases` without the extension, sorted.
///
/// # Errors
///
/// A folder or a file that cannot be read.
pub fn conformance_cases(repo: &Path) -> Result<Vec<Case>, String> {
    let mut files = Vec::new();
    for folder in CONFORMANCE_FOLDERS {
        collect_tests(&repo.join(folder), &mut files)?;
    }
    let cases = repo.join("tests/cases");
    let mut out = Vec::new();
    for file in files {
        let relative = file.strip_prefix(&cases).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = relative.with_extension("").to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        out.push(split_harness(&name, &String::from_utf8_lossy(&bytes)));
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn collect_tests(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.is_dir() {
            collect_tests(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "ts" || e == "tsx") {
            out.push(path);
        }
    }
    Ok(())
}

/// Writes the selection of `cases` to `out` and returns how many were kept.
///
/// # Errors
///
/// A file that cannot be written.
pub fn write_selection(cases: &[Case], out: &Path) -> Result<usize, String> {
    let rows: Vec<(String, Result<(), String>)> = cases.iter().map(|case| (case.name.clone(), select(case))).collect();
    let kept = rows.iter().filter(|(_, verdict)| verdict.is_ok()).count();
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(out, selection_tsv(&rows)).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(kept)
}

/// The commit of the official repository pinned as `typescript-tests` in `scripts/fetch-pinned.sh`.
const TESTS_COMMIT: &str = "1e4744d68260a7cb91b62b12edc3f6a2187faaf1";

/// The extraction of the pinned official repository's test cases under `root/target/tools/typescript-tests`,
/// downloaded and checked with `scripts/fetch-pinned.sh` the first time.
///
/// # Errors
///
/// A download, checksum or extraction that fails.
pub fn pinned_conformance(root: &Path) -> Result<PathBuf, String> {
    let dir = root.join("target/tools/typescript-tests");
    if dir.join(CONFORMANCE_FOLDERS[0]).is_dir() {
        return Ok(dir);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let fetched = Command::new("bash")
        .current_dir(root)
        .args(["scripts/fetch-pinned.sh", "typescript-tests"])
        .arg(&dir)
        .output()
        .map_err(|e| format!("fetch-pinned.sh: {e}"))?;
    if !fetched.status.success() {
        return Err(format!("fetch-pinned.sh typescript-tests: {}", String::from_utf8_lossy(&fetched.stderr)));
    }
    let archive = String::from_utf8_lossy(&fetched.stdout).trim().to_owned();
    let top = format!("TypeScript-{TESTS_COMMIT}");
    let untar = Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&dir)
        .arg("--strip-components=1")
        .args(CONFORMANCE_FOLDERS.map(|folder| format!("{top}/{folder}")))
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    if !untar.success() {
        return Err(format!("{archive}: the test cases could not be extracted"));
    }
    Ok(dir)
}

/// rt's findings on `case`: each type error of `rtc-types` at its line and UTF-16 column, with the first official
/// number of its code (0 for `type::other`).
#[must_use]
pub fn rt_findings(case: &Case) -> Vec<Finding> {
    let files: Vec<rtc_types::File<'_>> =
        case.files.iter().map(|(name, text)| rtc_types::File { name, text }).collect();
    let checked = rtc_types::check(&files);
    checked
        .diagnostics
        .iter()
        .filter_map(|d| {
            let (name, text) = &case.files[d.file];
            let at = LineIndex::new(text).position(d.start);
            // A strict-mode rule is rt's own unless the official compiler reports the same use as a type error.
            let code = match rtc_types::codes::STRICT_OFFICIAL.iter().find(|(code, _)| *code == d.code) {
                _ if d.official != 0 => d.official,
                Some((_, official)) => *official,
                None if d.code.starts_with("strict::") => return None,
                None => rtc_types::codes::CODES
                    .iter()
                    .find(|c| c.name == d.code)
                    .and_then(|c| c.official.first().copied())
                    .unwrap_or(0),
            };
            // The official compiler names a file named from the root (`/a.ts`) or the folder (`./a.ts`) by its name.
            let file = name.trim_start_matches("./").trim_start_matches('/').to_owned();
            Some(Finding { file, line: at.line, column: at.column, code })
        })
        .collect()
}

/// The rt corpus: every `.ts` program under `dir` (`crates/rtc-tests/types`), named by its path under `dir` without
/// the extension, sorted.
///
/// # Errors
///
/// A folder or a file that cannot be read.
pub fn rt_cases(dir: &Path) -> Result<Vec<Case>, String> {
    let mut files = Vec::new();
    collect_tests(dir, &mut files)?;
    let mut out = Vec::new();
    for file in files.into_iter().filter(|f| f.extension().is_some_and(|e| e == "ts" || e == "tsx")) {
        let relative = file.strip_prefix(dir).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = relative.with_extension("").to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        out.push(split_harness(&name, &text));
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// The heading of `known-differences.md` over the tests that a defect of the checker leaves at other positions.
const DEFECTS: &str = "## Defects of the checker";

/// The tests named in `known-differences.md`: the first cell of each table row, between backticks. Those over the
/// heading of the defects differ by a decision.
#[must_use]
pub fn known_differences(text: &str) -> Known {
    let (decided, open) = text.split_once(DEFECTS).unwrap_or((text, ""));
    let names = |rows: &str| {
        rows.lines()
            .filter_map(|line| line.strip_prefix("| `"))
            .filter_map(|rest| rest.split_once('`').map(|(name, _)| name.to_owned()))
            .collect()
    };
    Known { decided: names(decided), open: names(open) }
}

/// How many cases are checked at once: the number in `RT_WORKERS`, for a machine other builds share, or one per
/// core.
#[must_use]
pub fn workers(limit: Option<&str>, cores: usize) -> usize {
    limit.and_then(|n| n.parse().ok()).filter(|n| *n > 0).unwrap_or(cores)
}

/// The comparison of each case with `tsc`, its projects made under `work`, on `workers` threads.
///
/// # Errors
///
/// The first case the official compiler cannot check.
///
/// # Panics
///
/// When a worker panicked while it held the results.
pub fn comparisons(
    cases: &[Case],
    tsc: &Tsc,
    work: &Path,
    workers: usize,
) -> Result<Vec<(String, Comparison)>, String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..workers.max(1) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(case) = cases.get(i) else { break };
                    let dir = work.join(format!("case-{i}"));
                    let outcome = tsc.findings(case, &dir).map(|official| differences(&official, &rt_findings(case)));
                    results.lock().expect("the results").push((case.name.clone(), outcome));
                }
            });
        }
    });
    let mut collected = results.into_inner().expect("the results");
    collected.sort_by(|a, b| a.0.cmp(&b.0));
    collected.into_iter().map(|(name, outcome)| outcome.map(|o| (name, o))).collect()
}

/// Where a file of a case goes in the project: a module of the standard library (`rt:…`) under `.rt/types/rt`,
/// where the project's `paths` find it; any other file under `src`.
#[must_use]
pub fn project_path(project: &Path, name: &str) -> PathBuf {
    match name.strip_prefix("rt:") {
        Some(module) => project.join(".rt/types/rt").join(inside(module)),
        None => project.join("src").join(inside(name)),
    }
}

/// A file name of a case as a relative path: the official tests name files from the root (`/proj/a.ts`) or climb
/// (`../a.ts`), which here stay inside the folder they go to.
#[must_use]
pub fn inside(name: &str) -> PathBuf {
    Path::new(name)
        .components()
        .filter_map(|part| match part {
            std::path::Component::Normal(part) => Some(part),
            _ => None,
        })
        .collect()
}
