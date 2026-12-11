//! `cargo xtask coverage --min <n> [--unit <crate>]` (001 FR-010): line, function and branch coverage per crate with
//! the pinned nightly, `target/coverage/summary.json` and an HTML report.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ctx;
use crate::gates::{INHERITED_BUILD_ENV, NIGHTLY};
use crate::json::{self, Value};

/// Covered and total count of one metric.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Metric {
    /// Covered items (whole numbers, kept as `f64` like the JSON they come from).
    pub covered: f64,
    /// All items.
    pub count: f64,
}

impl Metric {
    /// Percentage, 100 when there is nothing to cover.
    #[must_use]
    pub fn percent(self) -> f64 {
        if self.count <= 0.0 { 100.0 } else { self.covered * 100.0 / self.count }
    }

    fn add(&mut self, other: Metric) {
        self.covered += other.covered;
        self.count += other.count;
    }
}

/// The three metrics of one crate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Summary {
    /// Lines.
    pub lines: Metric,
    /// Functions.
    pub functions: Metric,
    /// Branches.
    pub branches: Metric,
}

fn metric(summary: &Value, name: &str) -> Metric {
    let field = |key: &str| summary.get(name).and_then(|m| m.get(key)).and_then(Value::as_f64).unwrap_or(0.0);
    Metric { covered: field("covered"), count: field("count") }
}

/// The crate of `file` when it is a source file under `crates/<name>/src/` of `root`.
fn crate_of(root_prefix: &str, file: &str) -> Option<String> {
    let rest = file.strip_prefix(root_prefix)?;
    let (krate, path) = rest.split_once('/')?;
    path.starts_with("src/").then(|| krate.to_owned())
}

/// Function coverage per crate from the `functions` of an `llvm-cov export` report. The same function compiled into
/// several test executables appears once per copy with different symbol names; a function is one source position
/// (file, line, column) and is covered when any copy ran, as `llvm-cov` defines function coverage.
#[must_use]
pub fn functions(report: &Value, root: &Path) -> BTreeMap<String, Metric> {
    let prefix = format!("{}/crates/", root.to_string_lossy());
    let mut seen: BTreeMap<(String, String, u64, u64), bool> = BTreeMap::new();
    let all = report.get("data").and_then(Value::as_array).into_iter().flatten().filter_map(|d| d.get("functions"));
    for function in all.filter_map(Value::as_array).flatten() {
        let file = function.get("filenames").and_then(Value::as_array).and_then(|f| f.first()).and_then(Value::as_str);
        let region =
            function.get("regions").and_then(Value::as_array).and_then(|r| r.first()).and_then(Value::as_array);
        let (Some(file), Some(region)) = (file, region) else { continue };
        let Some(krate) = crate_of(&prefix, file) else { continue };
        let at =
            |i: usize| region.get(i).and_then(Value::as_f64).map_or(0, |n| n.to_string().parse::<u64>().unwrap_or(0));
        let ran = function.get("count").and_then(Value::as_f64).is_some_and(|c| c > 0.0);
        let key = (krate, file.to_owned(), at(0), at(1));
        let entry = seen.entry(key).or_insert(false);
        *entry |= ran;
    }
    let mut out: BTreeMap<String, Metric> = BTreeMap::new();
    for ((krate, ..), ran) in seen {
        let metric = out.entry(krate).or_default();
        metric.count += 1.0;
        if ran {
            metric.covered += 1.0;
        }
    }
    out
}

fn number(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(0.0)
}

/// Branch coverage of one file from the `branches` of an `llvm-cov export` report. Each entry is `[line, column,
/// end line, end column, true count, false count, …]`, once per compiled copy of the code; a branch is one source
/// position with two outcomes, and an outcome is covered when any copy took it.
#[must_use]
pub fn branches(file: &Value) -> Metric {
    let mut seen: BTreeMap<[u64; 4], (bool, bool)> = BTreeMap::new();
    for entry in file.get("branches").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_array) {
        let at = |i: usize| number(entry.get(i)).to_string().parse::<u64>().unwrap_or(0);
        let outcome = seen.entry([at(0), at(1), at(2), at(3)]).or_insert((false, false));
        outcome.0 |= number(entry.get(4)) > 0.0;
        outcome.1 |= number(entry.get(5)) > 0.0;
    }
    let mut metric = Metric::default();
    for (taken, not_taken) in seen.values() {
        metric.count += 2.0;
        metric.covered += f64::from(u8::from(*taken) + u8::from(*not_taken));
    }
    metric
}

/// Sums the files of an `llvm-cov export` report per crate, counting only `crates/<name>/src/`; functions come from
/// [`functions`].
#[must_use]
pub fn aggregate(report: &Value, root: &Path) -> BTreeMap<String, Summary> {
    let prefix = format!("{}/crates/", root.to_string_lossy());
    let mut out: BTreeMap<String, Summary> = BTreeMap::new();
    let files = report.get("data").and_then(Value::as_array).into_iter().flatten().filter_map(|d| d.get("files"));
    for file in files.filter_map(Value::as_array).flatten() {
        let Some(name) = file.get("filename").and_then(Value::as_str) else { continue };
        let Some(krate) = crate_of(&prefix, name) else { continue };
        let Some(summary) = file.get("summary") else { continue };
        let entry = out.entry(krate).or_default();
        entry.lines.add(metric(summary, "lines"));
        entry.branches.add(branches(file));
    }
    for (krate, metric) in functions(report, root) {
        out.entry(krate).or_default().functions = metric;
    }
    out
}

/// One message per crate metric below `min` percent.
#[must_use]
pub fn failures(summaries: &BTreeMap<String, Summary>, min: f64) -> Vec<String> {
    let mut out = Vec::new();
    for (krate, s) in summaries {
        for (name, m) in [("lines", s.lines), ("functions", s.functions), ("branches", s.branches)] {
            if m.percent() < min {
                out.push(format!(
                    "crate `{krate}`: {name} {:.1} % ({}/{}) below {min} %",
                    m.percent(),
                    m.covered,
                    m.count
                ));
            }
        }
    }
    out
}

/// The JSON of `target/coverage/summary.json`.
#[must_use]
pub fn summary_json(summaries: &BTreeMap<String, Summary>) -> String {
    let mut out = String::from("{");
    for (i, (krate, s)) in summaries.iter().enumerate() {
        let sep = if i == 0 { "" } else { "," };
        let _ = write!(out, "{sep}\"{krate}\":{{");
        for (j, (name, m)) in
            [("lines", s.lines), ("functions", s.functions), ("branches", s.branches)].iter().enumerate()
        {
            let sep = if j == 0 { "" } else { "," };
            let _ = write!(
                out,
                "{sep}\"{name}\":{{\"covered\":{},\"count\":{},\"percent\":{:.2}}}",
                m.covered,
                m.count,
                m.percent()
            );
        }
        out.push('}');
    }
    out.push_str("}\n");
    out
}

/// Paths of the test executables named in `cargo test --no-run --message-format=json` output.
#[must_use]
pub fn executables(cargo_json: &str) -> Vec<PathBuf> {
    cargo_json
        .lines()
        .filter_map(|line| json::parse(line).ok())
        .filter_map(|v| v.get("executable").and_then(Value::as_str).map(PathBuf::from))
        .collect()
}

fn output(command: &mut Command, what: &str) -> Result<String, String> {
    let out = ctx(command.output(), format!("coverage: cannot run {what}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("coverage: {what} failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn cargo(root: &Path, dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    for name in INHERITED_BUILD_ENV {
        command.env_remove(name);
    }
    command
        .arg(format!("+{NIGHTLY}"))
        .args(args)
        .current_dir(root)
        .env("RUSTFLAGS", "-C instrument-coverage -Z coverage-options=branch")
        .env("RUSTC_WRAPPER", "")
        .env("CARGO_INCREMENTAL", "0")
        .env("CARGO_TARGET_DIR", dir.join("build"))
        .env("LLVM_PROFILE_FILE", dir.join("profraw/%p-%m.profraw"));
    command
}

fn llvm_bin() -> Result<PathBuf, String> {
    let sysroot =
        output(Command::new("rustc").arg(format!("+{NIGHTLY}")).args(["--print", "sysroot"]), "rustc --print sysroot")?;
    let info = output(Command::new("rustc").arg(format!("+{NIGHTLY}")).arg("-vV"), "rustc -vV")?;
    let host = info.lines().find_map(|l| l.strip_prefix("host: ")).ok_or("coverage: no host in rustc -vV")?;
    Ok(Path::new(sysroot.trim()).join("lib/rustlib").join(host).join("bin"))
}

/// The summaries of `unit` alone when one is given: the tests of one crate also run code of the crates it uses, and those
/// crates are measured by their own tests.
fn select(mut summaries: BTreeMap<String, Summary>, unit: Option<&str>) -> BTreeMap<String, Summary> {
    if let Some(unit) = unit {
        summaries.retain(|name, _| name == unit);
    }
    summaries
}

/// Builds and runs the tests with coverage, writes the reports, and checks every crate against `min`.
///
/// # Errors
///
/// A tool that fails, or one message per crate metric below `min`.
pub fn run(root: &Path, min: f64, unit: Option<&str>) -> Result<BTreeMap<String, Summary>, String> {
    let dir = root.join("target/coverage");
    let _ = std::fs::remove_dir_all(dir.join("profraw"));
    let selection: Vec<&str> = unit.map_or_else(|| vec!["--workspace"], |u| vec!["--package", u]);
    let mut test = vec!["test"];
    test.extend(&selection);
    output(&mut cargo(root, &dir, &test), "the instrumented tests")?;
    test.extend(["--no-run", "--message-format=json"]);
    let bins = executables(&output(&mut cargo(root, &dir, &test), "the test build list")?);
    let tools = llvm_bin()?;
    let profiles: Vec<PathBuf> = ctx(crate::check_deps::files(&dir.join("profraw")), "coverage")?;
    let merged = dir.join("merged.profdata");
    output(
        Command::new(tools.join("llvm-profdata")).args(["merge", "-sparse", "-o"]).arg(&merged).args(&profiles),
        "llvm-profdata",
    )?;
    let objects: Vec<String> = bins.iter().map(|b| format!("-object={}", b.display())).collect();
    let ignore = "--ignore-filename-regex=(/rustc/|/rustlib/|/\\.cargo/)";
    let profile = format!("-instr-profile={}", merged.display());
    let report = output(
        Command::new(tools.join("llvm-cov")).args(["export", ignore, &profile]).args(&objects),
        "llvm-cov export",
    )?;
    let html = format!("-output-dir={}", dir.join("html").display());
    output(
        Command::new(tools.join("llvm-cov")).args(["show", "-format=html", ignore, &profile, &html]).args(&objects),
        "llvm-cov show",
    )?;
    ctx(std::fs::write(dir.join("export.json"), &report), "coverage")?;
    let canonical = ctx(root.canonicalize(), "coverage")?;
    let summaries = select(aggregate(&json::parse(&report)?, &canonical), unit);
    ctx(std::fs::write(dir.join("summary.json"), summary_json(&summaries)), "coverage")?;
    let failed = failures(&summaries, min);
    if failed.is_empty() { Ok(summaries) } else { Err(failed.join("\n")) }
}

#[cfg(test)]
mod tests {
    use super::{Metric, aggregate, executables, failures, select, summary_json};
    use crate::json::parse;
    use std::path::Path;

    #[test]
    fn a_unit_keeps_its_own_crate_only() {
        let report = parse(
            r#"{"data":[{"files":[
            {"filename":"/r/crates/a/src/lib.rs","summary":{"lines":{"covered":1,"count":1}}},
            {"filename":"/r/crates/b/src/lib.rs","summary":{"lines":{"covered":0,"count":1}}}
            ]}]}"#,
        )
        .expect("json");
        let all = aggregate(&report, Path::new("/r"));
        assert_eq!(select(all.clone(), None).len(), 2);
        assert_eq!(select(all, Some("a")).keys().collect::<Vec<_>>(), ["a"]);
    }

    #[test]
    fn aggregates_src_files_per_crate_and_reports_low_metrics() {
        let report = parse(
            r#"{"data":[{"files":[
            {"filename":"/r/crates/a/src/lib.rs","summary":{"lines":{"covered":9,"count":10}},"branches":[[4,8,4,12,3,0,0,0,4],[4,8,4,12,0,0,0,0,4]]},
            {"filename":"/r/crates/a/src/x.rs","summary":{"lines":{"covered":10,"count":10}}},
            {"filename":"/r/crates/a/tests/t.rs","summary":{"lines":{"covered":0,"count":99}}},
            {"filename":"/elsewhere/lib.rs","summary":{}},
            {"filename":"/r/crates/b","summary":{}},
            {"filename":"/r/crates/a/src/no_summary.rs"},
            {"summary":{}}
            ]}]}"#,
        )
        .expect("json");
        let all = aggregate(&report, Path::new("/r"));
        assert_eq!(all.len(), 1);
        let a = all["a"];
        assert_eq!((a.lines, a.branches), (Metric { covered: 19.0, count: 20.0 }, Metric { covered: 1.0, count: 2.0 }));
        assert_eq!(a.functions, Metric::default());
        assert_eq!(failures(&all, 95.0), ["crate `a`: branches 50.0 % (1/2) below 95 %"]);
        assert!(summary_json(&all).starts_with("{\"a\":{\"lines\":{\"covered\":19,\"count\":20,\"percent\":95.00}"));
        assert!((Metric::default().percent() - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_function_compiled_twice_counts_once_and_is_covered_by_either_copy() {
        let report = parse(
            r#"{"data":[{"functions":[
            {"name":"_a1","count":0,"filenames":["/r/crates/a/src/lib.rs"],"regions":[[3,1,5,2]]},
            {"name":"_a2","count":4,"filenames":["/r/crates/a/src/lib.rs"],"regions":[[3,1,5,2]]},
            {"name":"_b","count":0,"filenames":["/r/crates/a/src/lib.rs"],"regions":[[9,1,9,9]]},
            {"name":"_t","count":1,"filenames":["/r/crates/a/tests/t.rs"],"regions":[[1,1,1,1]]},
            {"name":"_x","count":1}
            ]}]}"#,
        )
        .expect("json");
        let all = super::functions(&report, Path::new("/r"));
        assert_eq!(all["a"], Metric { covered: 1.0, count: 2.0 });
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn finds_test_executables_in_cargo_messages() {
        let out = "{\"reason\":\"compiler-artifact\",\"executable\":null}\nnot json\n{\"executable\":\"/t/a-1\"}\n";
        assert_eq!(executables(out), [Path::new("/t/a-1")]);
    }
}
