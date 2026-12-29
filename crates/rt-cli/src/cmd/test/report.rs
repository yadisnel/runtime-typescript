//! What `rt test` prints: a line for each file, what failed, and how many tests passed.

use std::fmt::Write as _;
use std::time::Duration;

use rt_json_core::{Object, Value, to_string};

use super::FileRun;
use super::records::Problem;
use super::results::Ran;

/// The report for a person.
#[must_use]
pub fn text(files: &[FileRun], seed: &str, time: Duration) -> String {
    let mut out = String::new();
    // Writing to a string cannot fail.
    for file in files.iter().filter(|file| !file.results.is_empty()) {
        let state = if file.results.failures() == 0 { "ok" } else { "FAILED" };
        let millis: f64 = file.results.tests.iter().map(|test| test.millis).sum();
        let tests = counted(file.results.tests.len(), "test");
        let _ = writeln!(out, "{state:<6}  {}  {tests}, {millis:.0} ms", file.path);
    }
    for file in files {
        failures(&mut out, file);
    }
    let tests = || files.iter().flat_map(|file| &file.results.tests);
    let failed: usize = files.iter().map(|file| file.results.failures()).sum();
    let passed = tests().filter(|test| test.problems.is_empty()).count();
    let _ = writeln!(out, "\n{passed} passed, {failed} failed in {:.2} s; seed {seed}", time.as_secs_f64());
    let sum = |of: fn(&FileRun) -> usize| files.iter().map(of).sum::<usize>();
    let changes = [
        (sum(|file| file.changes.added), "written"),
        (sum(|file| file.changes.updated), "changed"),
        (sum(|file| file.changes.removed), "removed"),
    ];
    for (count, what) in changes.into_iter().filter(|(count, _)| *count > 0) {
        let _ = writeln!(out, "{} {what}", counted(count, "snapshot"));
    }
    out
}

fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

fn failures(out: &mut String, file: &FileRun) {
    for test in file.results.tests.iter().filter(|test| !test.problems.is_empty()) {
        failure(out, &file.path, &test.name, &test.problems);
        if !test.output.is_empty() {
            let _ = writeln!(out, "  it wrote:");
            indented(out, &test.output, 4);
        }
    }
    for (name, problem) in &file.results.others {
        failure(out, &file.path, name, std::slice::from_ref(problem));
    }
}

fn failure(out: &mut String, path: &str, name: &str, problems: &[Problem]) {
    let _ = writeln!(out, "\nFAILED  {path} > {name}");
    for problem in problems {
        indented(out, &problem.text, 2);
        indented(out, &problem.stack, 4);
    }
}

fn indented(out: &mut String, text: &str, width: usize) {
    for line in text.lines() {
        let line = format!("{:width$}{line}", "");
        let _ = writeln!(out, "{}", line.trim_end());
    }
}

/// The report for a program: one JSON value.
#[must_use]
pub fn json(files: &[FileRun], seed: &str) -> String {
    let files = files.iter().map(|file| {
        let tests = file.results.tests.iter().map(test_json).collect();
        let others = file.results.others.iter().map(|(name, problem)| {
            let fields =
                [("name", Value::from(name.as_str())), ("problems", Value::Array(vec![problem_json(problem)]))];
            object(fields)
        });
        object([
            ("path", Value::from(file.path.as_str())),
            ("tests", Value::Array(tests)),
            ("others", Value::Array(others.collect())),
        ])
    });
    let report = object([("seed", Value::from(seed)), ("files", Value::Array(files.collect()))]);
    to_string(&report).unwrap_or_default() + "\n"
}

fn test_json(test: &Ran) -> Value {
    object([
        ("name", Value::from(test.name.as_str())),
        ("passed", Value::from(test.problems.is_empty())),
        ("ms", Value::from(test.millis)),
        ("problems", Value::Array(test.problems.iter().map(problem_json).collect())),
        ("output", Value::from(test.output.as_str())),
    ])
}

fn problem_json(problem: &Problem) -> Value {
    object([("text", Value::from(problem.text.as_str())), ("stack", Value::from(problem.stack.as_str()))])
}

fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    let mut object = Object::default();
    for (name, value) in fields {
        object.insert(name.to_owned(), value);
    }
    Value::Object(object)
}
