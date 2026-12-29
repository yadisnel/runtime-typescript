//! crates: rtc-resolve, rtc-syntax
//! Module resolution and entry points (006 FR-005 to FR-011, T017): any input, read as a tree of files and links and a
//! list of specifiers, resolves each specifier from each file, finds the entry points and routes and builds the graph
//! without a panic. The first line holds the specifiers, separated by spaces; each later line is a file path, or
//! `<path> -> <target>` for a symbolic link, and a file's text is its own path.

use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Dependency, ModuleRef, Root, resolve};

const STACK: usize = 256 << 20;

pub fn fuzz(data: &[u8]) {
    let text = String::from_utf8_lossy(data).into_owned();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || run(&text))
        .expect("a fuzzing thread")
        .join()
        .expect("no panic");
}

fn run(text: &str) {
    let mut lines = text.lines();
    let specifiers: Vec<&str> = lines.next().unwrap_or_default().split(' ').filter(|s| !s.is_empty()).collect();
    let mut provider = MemoryProvider::default();
    let mut files = Vec::new();
    for line in lines.take(64) {
        let path = |p: &str| format!("/p/{}", p.trim_start_matches('/'));
        match line.split_once(" -> ") {
            Some((link, target)) => provider.insert_link(&path(link), target),
            None => {
                provider.insert_file(&path(line), line.as_bytes().to_vec());
                files.push(line.trim_start_matches('/').to_owned());
            }
        }
    }
    let mut context =
        Context { project: "/p".to_owned(), toolchain: "/p/toolchain".to_owned(), rtx: true, ..Context::default() };
    context
        .dependencies
        .insert("dep".to_owned(), Dependency { folder: "/p/deps/dep".to_owned(), ..Dependency::default() });
    context.crates.insert("c".to_owned());
    for file in files.iter().take(16) {
        for root in [Root::Project, Root::Std, Root::Dependency("dep".to_owned())] {
            let from = ModuleRef { root, path: file.clone() };
            for specifier in specifiers.iter().take(16) {
                let _ = resolve(&provider, &context, &from, specifier, false);
                let _ = resolve(&provider, &context, &from, specifier, true);
            }
        }
    }
    let found = entries(&provider, "/p");
    let _ = build(&provider, &context, &found);
}
