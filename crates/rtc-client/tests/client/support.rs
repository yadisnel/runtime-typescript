//! A program with the modules of `std/ui/`, and its JavaScript.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rtc_client::{Client, NoStubs, Settings, Wanted, write};
use rtc_resolve::entries::{Entries, Entry, EntryKind};
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Root};
use rtc_types::ir::Program;
use rtc_types::{Checked, File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../../rt-project/templates/new/rt-env.d.ts");

fn library() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std")
}

/// The text of the file `path` of `std/`.
pub fn library_text(path: &str) -> Option<String> {
    std::fs::read_to_string(library().join(path)).ok()
}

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

/// The checked program of `files`, given as name and text. The first one imports the others.
pub fn with_errors(files: &[(&str, &str)]) -> Checked {
    let mut provider = MemoryProvider::default();
    insert(&mut provider, &library(), "/toolchain/std");
    for (name, text) in files {
        provider.insert_file(&format!("/project/{name}"), text.as_bytes().to_vec());
    }
    let context = Context { project: "/project".to_owned(), toolchain: "/toolchain".to_owned(), ..Default::default() };
    let main = Entry { path: files[0].0.to_owned(), kind: EntryKind::Main, patterns: Vec::new() };
    let graph = build(&provider, &context, &Entries { entries: vec![main], ..Default::default() });
    assert_eq!(graph.diagnostics, []);
    let parts: Vec<(String, String)> = graph
        .modules
        .iter()
        .map(|module| {
            let name = if module.root == Root::Std { format!("rt:{}", module.path) } else { module.path.clone() };
            (name, String::from_utf8(module.source.clone()).expect("a text"))
        })
        .collect();
    let linked = graph.modules.into_iter().zip(&parts).map(|(module, (name, text))| {
        let imports = module.imports.into_iter().filter_map(|edge| Some((edge.specifier, edge.target?)));
        Linked { file: File { name, text }, module: module.program, imports: imports.collect() }
    });
    check_linked(linked.collect(), ENVIRONMENT)
}

/// The checked program of `files`, which must have no type errors.
pub fn checked(files: &[(&str, &str)]) -> Checked {
    let checked = with_errors(files);
    assert_eq!(checked.diagnostics, [], "the program has type errors");
    checked
}

/// The JavaScript of the exports `wanted` of the first file.
pub fn client(files: &[(&str, &str)], wanted: &[&str], is_release: bool) -> Client {
    client_served(files, wanted, is_release, &|name, _| format!("{name}.js"))
}

/// The same with the names that `served` gives to the files.
pub fn client_served(
    files: &[(&str, &str)],
    wanted: &[&str],
    is_release: bool,
    served: &dyn Fn(&str, &[u8]) -> String,
) -> Client {
    written(&checked(files).program, wanted, is_release, served)
}

/// The JavaScript of the exports `wanted` of the first file of `program`.
pub fn written(program: &Program, wanted: &[&str], is_release: bool, served: &dyn Fn(&str, &[u8]) -> String) -> Client {
    let wanted: Vec<Wanted> =
        wanted.iter().map(|name| Wanted { file: 0, export: (*name).to_owned(), props: None }).collect();
    let settings = Settings {
        is_release,
        is_hot: false,
        library: &library_text,
        messages: &HashMap::new(),
        stubs: &NoStubs,
        has_links: false,
        first: &[],
        served,
    };
    write(program, &wanted, &settings)
}

/// The text of the module `name`.
pub fn text<'c>(client: &'c Client, name: &str) -> &'c str {
    let module = client.modules.iter().find(|module| module.name == name);
    module.map_or_else(|| panic!("no module `{name}`"), |module| module.text.as_str())
}
