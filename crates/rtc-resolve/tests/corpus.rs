//! The resolution corpus of 006 T007 (`crates/rtc-tests/resolve`): one project per row of `contracts/resolution.md`
//! and per error code, each import with its expected target or code (FR-005 to FR-009, SC-001). The folders are read
//! into a `MemoryProvider`, symbolic links included, so the case rules of the disk play no part.

use std::fs;
use std::path::Path;

use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Dependency, ModuleRef, Root, TargetKind, resolve};

/// Where a case's files go in the provider.
const BASE: &str = "/case";

/// Copies a folder of the disk into the provider under `at`, links as links.
fn load(provider: &mut MemoryProvider, dir: &Path, at: &str) {
    let mut entries: Vec<_> = fs::read_dir(dir).expect("a folder").map(|e| e.expect("an entry")).collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().into_string().expect("a UTF-8 name");
        let path = format!("{at}/{name}");
        let kind = entry.file_type().expect("a type");
        if kind.is_symlink() {
            let target = fs::read_link(entry.path()).expect("a link");
            provider.insert_link(&path, target.to_str().expect("a UTF-8 target"));
        } else if kind.is_dir() {
            provider.insert_dir(&path);
            load(provider, &entry.path(), &path);
        } else {
            provider.insert_file(&path, fs::read(entry.path()).expect("a file"));
        }
    }
}

fn root(text: &str) -> Root {
    match text {
        "project" => Root::Project,
        "std" => Root::Std,
        other => Root::Dependency(other.strip_prefix("dependency:").expect("a root").to_owned()),
    }
}

fn kind(text: &str) -> TargetKind {
    match text {
        "source" => TargetKind::Source,
        "asset" => TargetKind::Asset,
        "json" => TargetKind::Json,
        "declaration" => TargetKind::Declaration,
        other => panic!("kind {other}"),
    }
}

/// Applies a context line of `case.txt`; false when the line is not one.
fn context_line(context: &mut Context, words: &[&str]) -> bool {
    match words {
        ["rtx"] => context.rtx = true,
        ["crate", name] => {
            context.crates.insert((*name).to_owned());
        }
        ["dependency", name, folder, exports @ ..] => {
            let exports = exports
                .chunks(2)
                .map(|pair| {
                    assert_eq!(pair[0], "export");
                    let (key, file) = pair[1].split_once('=').expect("key=file");
                    (key.to_owned(), file.to_owned())
                })
                .collect();
            let folder = format!("{BASE}/{folder}");
            let dependency = Dependency { folder, exports, ..Dependency::default() };
            context.dependencies.insert((*name).to_owned(), dependency);
        }
        _ => return false,
    }
    true
}

/// Whether an import line's expectation holds, from the words after `import`.
fn holds(provider: &MemoryProvider, context: &Context, from: &ModuleRef, rest: &[&str]) -> Result<(), String> {
    let arrow = rest.iter().position(|w| *w == "->").expect("->");
    let (specifier, json) = (rest[0], rest[..arrow].contains(&"json"));
    let got = resolve(provider, context, from, specifier, json);
    let ok = match &rest[arrow + 1..] {
        ["error", code] => got.as_ref().err().is_some_and(|e| e.code == *code),
        [k, r, path] => got.as_ref().is_ok_and(|t| t.kind == kind(k) && t.root == root(r) && t.path == *path),
        other => panic!("expectation {other:?}"),
    };
    if ok { Ok(()) } else { Err(format!("got {got:?}")) }
}

/// Runs one case and returns its wrong lines.
fn run(case: &Path, toolchain: &Path) -> Vec<String> {
    let mut provider = MemoryProvider::default();
    load(&mut provider, case, BASE);
    load(&mut provider, toolchain, &format!("{BASE}/_toolchain"));
    let mut context =
        Context { project: format!("{BASE}/project"), toolchain: format!("{BASE}/_toolchain"), ..Context::default() };
    let mut from = None;
    let mut wrong = Vec::new();
    let text = fs::read_to_string(case.join("case.txt")).expect("case.txt");
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() || context_line(&mut context, &words) {
            continue;
        }
        match words.as_slice() {
            ["from", r, path] => from = Some(ModuleRef { root: root(r), path: (*path).to_owned() }),
            ["import", rest @ ..] => {
                let from = from.as_ref().expect("a from line");
                if let Err(got) = holds(&provider, &context, from, rest) {
                    wrong.push(format!("{}: {line}: {got}", case.display()));
                }
            }
            other => panic!("line {other:?}"),
        }
    }
    wrong
}

#[test]
fn every_case_of_the_corpus_resolves_as_expected() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/resolve");
    let toolchain = corpus.join("_toolchain");
    let mut cases: Vec<_> = fs::read_dir(&corpus)
        .expect("the corpus")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.join("case.txt").is_file())
        .collect();
    cases.sort();
    assert!(cases.len() >= 19, "{} cases", cases.len());
    let wrong: Vec<String> = cases.iter().flat_map(|case| run(case, &toolchain)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
