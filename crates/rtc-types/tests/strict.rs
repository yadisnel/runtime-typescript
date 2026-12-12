//! The strict-mode rules (007 T011, FR-006) on the strict suite of 003: each rejected program gets its
//! `strict::<name>` diagnostic where its `.expected` puts it, with its message and the label under the carets, and no
//! type error; its `.fixed` program and every accepted program get no strict-mode diagnostic.

use std::path::{Path, PathBuf};

use rtc_syntax::source_map::LineIndex;
use rtc_types::{File, check};

fn suite(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/strict").join(folder)
}

/// The rejected programs whose rule comes with a later task of 007, each with that task.
const LATER: [(&str, &str); 6] = [
    ("object-coercion", "T013, classes"),
    ("generic-depth", "T014, generics"),
    ("object-spread", "T014, generics"),
    ("unknown-escape", "T014, generics"),
    ("decorator-shape", "T019, decorators"),
    ("legacy-decorator", "T019, decorators"),
];

/// The files of a program: `<name>.ts` as `main.ts`, or every file of the folder `<name>`.
fn program(path: &Path) -> Vec<(String, String)> {
    if path.is_dir() {
        let mut files: Vec<(String, String)> = std::fs::read_dir(path)
            .expect("the program's folder")
            .map(|e| e.expect("an entry").path())
            .map(|p| {
                let name = p.file_name().expect("a name").to_string_lossy().into_owned();
                (name, std::fs::read_to_string(&p).expect("a file"))
            })
            .collect();
        files.sort();
        files
    } else {
        vec![("main.ts".to_owned(), std::fs::read_to_string(path).expect("a program"))]
    }
}

/// What a `.expected` file says: the code, the file, line and column, the caret width, the message and the label.
struct Expected {
    code: String,
    file: String,
    line: u32,
    column: u32,
    width: u32,
    message: String,
    label: String,
}

fn expected(text: &str) -> Expected {
    let lines: Vec<&str> = text.lines().collect();
    let head = lines[0].strip_prefix("error[").expect("an error");
    let (code, message) = head.split_once("]: ").expect("a code and a message");
    let place = lines[1].trim_start().strip_prefix("--> src/").expect("a place");
    let parts: Vec<&str> = place.split(':').collect();
    let carets = lines[4].split_once(" | ").expect("a caret line").1;
    let start = carets.find('^').expect("carets");
    let width = carets[start..].chars().take_while(|c| *c == '^').count();
    let label = carets[start + width..].trim_start().to_owned();
    Expected {
        code: code.to_owned(),
        file: parts[0].to_owned(),
        line: parts[1].parse().expect("a line"),
        column: parts[2].parse().expect("a column"),
        width: u32::try_from(width).expect("a width"),
        message: message.to_owned(),
        label,
    }
}

/// The diagnostics of a program as (code, file, line, column, width, message, label).
fn diagnostics(files: &[(String, String)]) -> Vec<(String, String, u32, u32, u32, String, String)> {
    let inputs: Vec<File<'_>> = files.iter().map(|(n, t)| File { name: n, text: t }).collect();
    check(&inputs)
        .diagnostics
        .into_iter()
        .map(|d| {
            let (name, text) = &files[d.file];
            let at = LineIndex::new(text).position(d.start);
            let width = text[d.start as usize..d.end as usize].chars().count();
            (d.code.to_owned(), name.clone(), at.line, at.column, u32::try_from(width).expect("w"), d.message, d.label)
        })
        .collect()
}

fn rejected_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(suite("rejected"))
        .expect("the rejected folder")
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".expected").map(str::to_owned))
        .collect();
    names.sort();
    names
}

/// The program of a rejected name, and its fixed form.
fn rejected_paths(name: &str) -> (PathBuf, PathBuf) {
    let dir = suite("rejected");
    let program = if dir.join(name).is_dir() { dir.join(name) } else { dir.join(format!("{name}.ts")) };
    let fixed = if dir.join(format!("{name}.fixed")).is_dir() {
        dir.join(format!("{name}.fixed"))
    } else {
        dir.join(format!("{name}.fixed.ts"))
    };
    (program, fixed)
}

#[test]
fn each_rejected_program_gets_its_diagnostic_where_the_suite_expects_it() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for name in rejected_names() {
        if LATER.iter().any(|(later, _)| *later == name) {
            continue;
        }
        checked += 1;
        let (path, _) = rejected_paths(&name);
        let want = expected(&std::fs::read_to_string(suite("rejected").join(format!("{name}.expected"))).expect("e"));
        let got = diagnostics(&program(&path));
        let type_errors: Vec<_> = got.iter().filter(|d| d.0.starts_with("type::")).collect();
        if !type_errors.is_empty() {
            failures.push(format!("{name}: type errors {type_errors:?}"));
            continue;
        }
        let strict: Vec<_> = got.iter().filter(|d| d.0.starts_with("strict::")).collect();
        let first = strict.iter().find(|d| d.0 == want.code);
        let fits = first.is_some_and(|d| {
            (d.1.as_str(), d.2, d.3, d.4, d.5.as_str(), d.6.as_str())
                == (want.file.as_str(), want.line, want.column, want.width, want.message.as_str(), want.label.as_str())
        });
        if !fits || strict.iter().any(|d| d.0 != want.code) {
            failures.push(format!(
                "{name}: got {strict:?}\n  want {} {}:{}:{} width {} {:?} {:?}",
                want.code, want.file, want.line, want.column, want.width, want.message, want.label
            ));
        }
    }
    assert!(checked > 20, "{checked}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_fixed_program_gets_no_strict_diagnostic() {
    let mut failures = Vec::new();
    for name in rejected_names() {
        let (_, fixed) = rejected_paths(&name);
        let strict: Vec<_> =
            diagnostics(&program(&fixed)).into_iter().filter(|d| d.0.starts_with("strict::")).collect();
        if !strict.is_empty() {
            failures.push(format!("{name}: {strict:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_accepted_program_gets_no_strict_diagnostic() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for entry in std::fs::read_dir(suite("accepted")).expect("the accepted folder").flatten() {
        let path = entry.path();
        let is_program = path.is_dir() || path.extension().is_some_and(|e| e == "ts" || e == "tsx");
        if !is_program {
            continue;
        }
        checked += 1;
        let strict: Vec<_> = diagnostics(&program(&path)).into_iter().filter(|d| d.0.starts_with("strict::")).collect();
        if !strict.is_empty() {
            failures.push(format!("{}: {strict:?}", path.display()));
        }
    }
    assert!(checked > 30, "{checked}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_rejected_programs_left_for_later_tasks_are_still_in_the_suite() {
    let names = rejected_names();
    for (name, task) in LATER {
        assert!(names.iter().any(|n| n == name), "{name} ({task})");
    }
}
