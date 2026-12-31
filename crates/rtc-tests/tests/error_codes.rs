//! The registry of the codes of runtime errors: every code the runtime and the standard library throw is in
//! the table of `contracts/runtime-error-codes.md`, with its class, and none is there twice.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const REGISTRY: &str = "contracts/runtime-error-codes.md";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The code and the class of each row.
fn registry(text: &str) -> Vec<(String, String)> {
    let cell = |cell: &str| cell.trim().trim_matches('`').to_owned();
    let rows = text.lines().filter(|line| line.starts_with("| `ERR_"));
    rows.map(|row| {
        let cells: Vec<&str> = row.split('|').collect();
        (cell(cells[1]), cell(cells[2]))
    })
    .collect()
}

/// The code in text literals (`"ERR_…"`) of a source, each with the class the runtime names right before it, if any.
fn thrown(source: &str) -> Vec<(String, Option<&'static str>)> {
    const CLASSES: [(&str, &str); 9] = [
        ("ErrorClass::Error", "Error"),
        ("ErrorClass::Type", "TypeError"),
        ("ErrorClass::Range", "RangeError"),
        ("ErrorClass::Syntax", "SyntaxError"),
        ("ErrorClass::Reference", "ReferenceError"),
        ("ErrorClass::Uri", "URIError"),
        ("ErrorClass::Eval", "EvalError"),
        ("ErrorClass::Aggregate", "AggregateError"),
        ("ErrorClass::Suppressed", "SuppressedError"),
    ];
    source
        .match_indices("\"ERR_")
        .filter_map(|(at, _)| {
            let code = source[at + 1..].split('"').next()?;
            let whole = code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
            let before = source[..at].trim_end().trim_end_matches(',');
            let class = CLASSES.iter().find(|(written, _)| before.ends_with(written)).map(|(_, class)| *class);
            whole.then(|| (code.to_owned(), class))
        })
        .collect()
}

/// The sources under a folder that programs run: neither tests nor what is after `#[cfg(test)]`.
fn sources(folder: &Path, out: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs" || e == "ts") && !name.ends_with(".test.ts") {
            let text = std::fs::read_to_string(&path).expect("a source");
            let runs = text.split("#[cfg(test)]").next().unwrap_or_default().to_owned();
            out.push((path, runs));
        }
    }
}

/// What is wrong between a table and some sources.
fn problems(table: &str, sources: &[(PathBuf, String)]) -> Vec<String> {
    let mut known: BTreeMap<String, String> = BTreeMap::new();
    let mut found = Vec::new();
    for (code, class) in registry(table) {
        if known.insert(code.clone(), class).is_some() {
            found.push(format!("{code} is in the registry twice"));
        }
    }
    for (path, text) in sources {
        for (code, class) in thrown(text) {
            match (known.get(&code), class) {
                (None, _) => found.push(format!("{} throws {code}, which is not in the registry", path.display())),
                (Some(right), Some(class)) if right != class => {
                    found.push(format!("{} throws {code} as a {class}, and it is a {right}", path.display()));
                }
                _ => {}
            }
        }
    }
    found
}

/// The sources of the standard library and of the runtime.
fn sources_that_run() -> Vec<(PathBuf, String)> {
    let mut all = Vec::new();
    sources(&root().join("std"), &mut all);
    let crates = std::fs::read_dir(root().join("crates")).expect("crates").flatten();
    let run = ["rt-abi", "rt-gc", "rt-native", "rt-runtime", "rtc-lower", "rtc-ir"];
    for folder in crates {
        let name = folder.file_name().to_string_lossy().into_owned();
        if name.starts_with("rt-std-") || run.contains(&name.as_str()) {
            sources(&folder.path().join("src"), &mut all);
        }
    }
    all
}

#[test]
fn every_code_that_is_thrown_is_in_the_registry() {
    let table = std::fs::read_to_string(root().join(REGISTRY)).expect("the registry");
    assert!(registry(&table).len() > 50);
    let all = sources_that_run();
    assert!(all.iter().map(|(_, text)| thrown(text).len()).sum::<usize>() > 10, "the runtime throws errors");
    assert_eq!(problems(&table, &all), Vec::<String>::new());
}

#[test]
fn every_code_of_the_registry_is_thrown() {
    let table = std::fs::read_to_string(root().join(REGISTRY)).expect("the registry");
    let all = sources_that_run();
    let unused = registry(&table).into_iter().map(|(code, _)| code);
    // A code may also be written inside another text, as those that the compiler puts in the program.
    let unused: Vec<String> = unused.filter(|code| !all.iter().any(|(_, text)| text.contains(code.as_str()))).collect();
    assert_eq!(unused, Vec::<String>::new());
}

#[test]
fn what_is_wrong_is_found() {
    let table = "| `ERR_ONE` | `TypeError` | 005 | One |\n| `ERR_TWO` | `Error` | 005 | Two |\n| `ERR_ONE` | `Error` | 005 | |\n";
    let source = "error(ErrorClass::Range, \"ERR_ONE\", \"\"); throw(\n    ErrorClass::Error,\n    \"ERR_TWO\"); \"ERR_THREE\"; \"ERR_x\"";
    let found = problems(
        &table.replace("| `ERR_ONE` | `Error`", "| `ERR_ONE` | `TypeError`"),
        &[("a.rs".into(), source.into())],
    );
    assert_eq!(
        found,
        [
            "ERR_ONE is in the registry twice",
            "a.rs throws ERR_ONE as a RangeError, and it is a TypeError",
            "a.rs throws ERR_THREE, which is not in the registry",
        ]
    );
}
