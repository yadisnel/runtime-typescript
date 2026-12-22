//! The examples of the diagnostics catalogue compile as their pages state (016 story 2, SC-001): the wrong one gives
//! its code and the right one nothing. And every code the compiler crates name has its page.

use std::collections::BTreeSet;
use std::path::Path;

use rtc_diag::Code;
use rtc_diag::examples::{Example, examples};
use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::Context;

/// The codes whose program is not a text a page can hold, with the test that produces each.
const ELSEWHERE: [(&str, &str); 17] = [
    ("build::assets-too-large", "crates/rtc-link/tests/sections.rs"),
    ("build::dynamic-lib", "crates/rtc-link/tests/inputs.rs"),
    ("build::link", "crates/rtc-link/tests/link.rs"),
    ("build::target-missing", "crates/rtc-link/tests/inputs.rs"),
    ("build::unsupported", "crates/rt-cli/tests/build.rs"),
    ("module::no-export", "crates/rtc-resolve/tests/rules.rs"),
    ("module::rtx-experimental", "crates/rt-cli/tests/rtx.rs"),
    ("module::rtx-stable", "crates/rt-cli/tests/rtx.rs"),
    ("module::server-in-client", "crates/rtc-resolve/tests/graph.rs"),
    ("project::lock", "crates/rt-cli/tests/lock.rs"),
    ("project::manifest", "crates/rt-cli/tests/manifest.rs"),
    ("project::tsconfig-drift", "crates/rt-cli/tests/check.rs"),
    ("syntax::invalid-utf8", "crates/rtc-syntax/tests/parse.rs"),
    ("syntax::too-deep", "crates/rtc-syntax/tests/parse.rs"),
    ("syntax::too-large", "crates/rtc-syntax/tests/parse.rs"),
    ("type::jsx", "crates/rtc-tests/types/m3"),
    ("type::too-complex", "crates/rtc-types/src/type_ops.rs"),
];

/// The codes a project gives: its entry points, its module graph with the syntax of each module and, for a page about
/// types, its types.
fn codes(example: &Example, types: bool) -> Vec<String> {
    let mut provider = MemoryProvider::default();
    for (path, text) in &example.files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    let mut out: Vec<String> = found.diagnostics.iter().map(|d| d.code.to_owned()).collect();
    out.extend(graph.diagnostics.iter().map(|d| d.code.to_owned()));
    if types {
        let files: Vec<rtc_types::File<'_>> = example
            .files
            .iter()
            .map(|(path, text)| rtc_types::File { name: path.strip_prefix("src/").unwrap_or(path), text })
            .collect();
        out.extend(rtc_types::check(&files).diagnostics.iter().map(|d| d.code.to_owned()));
    }
    out
}

/// What the examples of a page do that the page does not state.
fn wrong_examples(code: Code) -> Vec<String> {
    let found = examples(code.page());
    let types = code.name().starts_with("type::") || code.name().starts_with("strict::");
    // `crates/rt-lint/tests/corpus.rs` runs the examples of the lint rules.
    if code.name().starts_with("lint::") || ELSEWHERE.iter().any(|(name, _)| *name == code.name()) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if found.iter().map(|e| e.wrong).collect::<Vec<_>>() != [true, false] {
        out.push(format!("{}: a page has a wrong example and a right one", code.name()));
    }
    for example in &found {
        let given = codes(example, types);
        if example.wrong && !given.iter().any(|c| c == code.name()) {
            out.push(format!("{}: the wrong example gives {given:?}", code.name()));
        }
        if !example.wrong && !given.is_empty() {
            out.push(format!("{}: the right example gives {given:?}", code.name()));
        }
    }
    out
}

#[test]
fn every_example_compiles_as_its_page_states() {
    let checked = std::thread::Builder::new()
        .stack_size(rtc_syntax::parse::PARSER_STACK)
        .spawn(|| Code::all().flat_map(wrong_examples).collect::<Vec<String>>())
        .expect("a thread");
    let failures = checked.join().expect("no panic");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_code_without_examples_has_its_program_in_a_suite() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (name, suite) in ELSEWHERE {
        assert!(Code::from_name(name).is_some(), "{name}");
        assert!(root.join(suite).exists(), "{suite}");
    }
}

/// The `"family::name"` strings of the sources under `folder`.
fn named(folder: &Path, out: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            named(&path, out);
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file");
        let quoted = text.split('"').filter(|piece| {
            piece.split_once("::").is_some_and(|(family, name)| {
                let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '-');
                word(family) && word(name)
            })
        });
        out.extend(quoted.map(str::to_owned));
    }
}

#[test]
fn every_code_of_the_compiler_has_its_page() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut used = BTreeSet::new();
    for name in ["rt-cli", "rtc-resolve", "rtc-syntax", "rtc-types"] {
        named(&crates.join(name).join("src"), &mut used);
    }
    assert!(used.len() > 80, "{} codes found", used.len());
    let missing: Vec<&String> = used.iter().filter(|code| Code::from_name(code).is_none()).collect();
    assert!(missing.is_empty(), "without a page: {missing:?}");
}
