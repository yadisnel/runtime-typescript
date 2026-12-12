//! `cargo xtask tsc-agree` (007 FR-010, FR-011): runs rt's type checker and the pinned official compiler on the rt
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
    /// The official compiler rejects the program and rt accepts it (SC-001).
    FalseAcceptance,
    /// Both reject, or rt rejects alone, at other positions (SC-002).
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

/// The harness options a selected test may set, with the values of rt's `tsconfig.json` (003
/// `contracts/project-config.md`), in lower case. Options that only shape the emitted files do not change checking.
const ALLOWED_OPTIONS: &[(&str, &[&str])] = &[
    ("strict", &["true"]),
    ("noimplicitany", &["true"]),
    ("strictnullchecks", &["true"]),
    ("strictfunctiontypes", &["true"]),
    ("strictbindcallapply", &["true"]),
    ("strictpropertyinitialization", &["true"]),
    ("noimplicitthis", &["true"]),
    ("alwaysstrict", &["true"]),
    ("useunknownincatchvariables", &["true"]),
    ("nouncheckedindexedaccess", &["true"]),
    ("exactoptionalpropertytypes", &["true"]),
    ("noimplicitoverride", &["true"]),
    ("nofallthroughcasesinswitch", &["true"]),
    ("target", &["es2024"]),
    ("moduledetection", &["force"]),
    ("noemit", &["true", "false"]),
    ("declaration", &["true", "false"]),
    ("sourcemap", &["true", "false"]),
    ("removecomments", &["true", "false"]),
];

/// Words that name a construct outside the subset (003 `contracts/strict-rules.md`, "Rejected"), and ambient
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

/// Whether `case` is inside the subset: `Ok` to keep it, or the reason to leave it out. The checks are conservative:
/// a case is left out when a word or a shape of a rejected construct appears outside strings and comments.
///
/// # Errors
///
/// The first reason, in the order: an option, a file kind, a syntax error, a construct.
pub fn select(case: &Case) -> Result<(), String> {
    for (key, value) in &case.options {
        let allowed = ALLOWED_OPTIONS
            .iter()
            .any(|(name, values)| name == key && values.contains(&value.to_ascii_lowercase().as_str()));
        if !allowed {
            return Err(format!("option {key}: {value}"));
        }
    }
    for (name, text) in &case.files {
        let kind = match name.rsplit('.').next() {
            Some("ts" | "mts") if !name.ends_with(".d.ts") => FileKind::Ts,
            Some("tsx") => FileKind::Tsx,
            _ => return Err(format!("file {name}")),
        };
        if !parse_file(text.as_bytes(), kind).diagnostics.is_empty() {
            return Err(format!("syntax {name}"));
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

/// The share of conformance cases whose positions may differ, in per mille (SC-002: agreement on 99 %).
const CONFORMANCE_DIFFERENCES_PER_MILLE: usize = 10;

/// The verdict on one corpus: no false acceptance anywhere (SC-001), no position difference on the rt corpus, and on
/// the conformance corpus at most 1 % of differences besides those listed in `known` (SC-002).
///
/// # Errors
///
/// A report that names the failing cases.
pub fn evaluate(corpus: Corpus, results: &[(String, Outcome)], known: &BTreeSet<String>) -> Result<String, String> {
    let named = |wanted: Outcome| -> Vec<&str> {
        results.iter().filter(|(_, o)| *o == wanted).map(|(name, _)| name.as_str()).collect()
    };
    let accepted = named(Outcome::FalseAcceptance);
    let differing: Vec<&str> = named(Outcome::Positions).into_iter().filter(|name| !known.contains(*name)).collect();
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
    if accepted.is_empty() && !too_many {
        return Ok(report);
    }
    for name in &accepted {
        let _ = writeln!(report, "false acceptance: {name}");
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
/// (003 `contracts/project-config.md`) with the case's files under `src`.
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
        let src = project.join("src");
        let write = |path: &Path, text: &str| -> Result<(), String> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
        };
        for (name, text) in rt_cli::templates::NEW {
            write(&project.join(name), text)?;
        }
        for (name, text) in &case.files {
            write(&src.join(name), text)?;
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
