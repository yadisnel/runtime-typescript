//! A program of the corpus checked with the modules of the library that it imports, as `rt build` does.

use std::path::Path;

use rtc_resolve::entries::{Entries, Entry, EntryKind};
use rtc_resolve::graph::{GraphModule, build};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Root};
use rtc_types::{Checked, File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../../rt-project/templates/new/rt-env.d.ts");

/// Puts the files of a folder at `to`.
fn insert(files: &mut MemoryProvider, folder: &Path, to: &str) {
    for entry in std::fs::read_dir(folder).expect("a folder of the library") {
        let path = entry.expect("an entry").path();
        let to = format!("{to}/{}", path.file_name().expect("a name").to_string_lossy());
        if path.is_dir() {
            insert(files, &path, &to);
        } else {
            files.insert_file(&to, std::fs::read(&path).expect("a file of the library"));
        }
    }
}

/// The modules that the program `text` reaches.
fn with_library(text: &str) -> Vec<GraphModule> {
    let mut files = MemoryProvider::default();
    insert(&mut files, &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std"), "/toolchain/std");
    files.insert_file("/project/main.ts", text.as_bytes().to_vec());
    let context = Context { project: "/project".to_owned(), toolchain: "/toolchain".to_owned(), ..Default::default() };
    let main = Entry { path: "main.ts".to_owned(), kind: EntryKind::Main, patterns: Vec::new() };
    let graph = build(&files, &context, &Entries { entries: vec![main], ..Default::default() });
    assert_eq!(graph.diagnostics, []);
    graph.modules
}

/// What `then` gives for the program `text`, checked, and its files.
pub fn checked<T>(text: &str, then: impl FnOnce(Checked, &[File<'_>]) -> T) -> T {
    let modules = with_library(text);
    let sources = modules.iter().map(|module| {
        let name = if module.root == Root::Std { format!("rt:{}", module.path) } else { module.path.clone() };
        (name, String::from_utf8(module.source.clone()).expect("a text"))
    });
    let sources: Vec<(String, String)> = sources.collect();
    let files: Vec<File<'_>> = sources.iter().map(|(name, text)| File { name, text }).collect();
    let linked = modules.into_iter().zip(&files).map(|(module, file)| {
        let imports = module.imports.into_iter().filter_map(|edge| Some((edge.specifier, edge.target?)));
        Linked { file: *file, module: module.program, imports: imports.collect() }
    });
    let checked = check_linked(linked.collect(), ENVIRONMENT);
    assert_eq!(checked.diagnostics, [], "the program has type errors");
    then(checked, &files)
}
