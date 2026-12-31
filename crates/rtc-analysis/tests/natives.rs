//! The native functions of `std/`: each one has its rule, and only a `native.ts` declares them.

use std::path::PathBuf;

use rtc_analysis::natives::{OPAQUE, function};

/// The modules that declare what the browser has.
const OF_THE_BROWSER: [&str; 3] = ["ui/client/dom.ts", "ui/client/measures.ts", "ui/client/worker_scope.ts"];

/// The names a `native.ts` declares.
fn declared(text: &str) -> Vec<&str> {
    let names = text.lines().filter_map(|line| line.strip_prefix("export declare function "));
    names.filter_map(|line| line.split(['<', '(']).next()).collect()
}

/// The modules of the library: the name of the folder of each one, whether it is a `native.ts`, and its text.
fn modules() -> Vec<(String, bool, String)> {
    let library = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../std");
    let entries = |dir: &PathBuf| std::fs::read_dir(dir).expect("a folder").map(|e| e.expect("an entry").path());
    let mut folders: Vec<PathBuf> = entries(&library).filter(|path| path.is_dir()).collect();
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        let name = folder.strip_prefix(&library).expect("a folder of the library").display().to_string();
        for path in entries(&folder) {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "ts")
                && !OF_THE_BROWSER.iter().any(|module| path.ends_with(module))
            {
                let text = std::fs::read_to_string(&path).expect("a file");
                found.push((name.clone(), path.ends_with("native.ts"), text));
            }
        }
    }
    found
}

#[test]
fn every_native_function_of_the_library_has_a_rule() {
    let modules = modules();
    let names: Vec<&str> = modules.iter().filter(|m| m.1).flat_map(|(_, _, text)| declared(text)).collect();
    assert!(names.contains(&"elementAt") && names.contains(&"textOf"), "{names:?}");
    let opaque: Vec<&&str> = names.iter().filter(|name| function(name) == OPAQUE).collect();
    assert!(opaque.is_empty(), "{opaque:?}");
}

#[test]
fn only_a_native_module_declares_functions_without_a_body_and_its_folder_uses_them() {
    let modules = modules();
    for (folder, _, text) in modules.iter().filter(|m| !m.1) {
        // A namespace has only types, as `JSX` in `ui/jsx-runtime.ts`.
        let is_native = |line: &&str| {
            let rest = line.strip_prefix("export ").unwrap_or(line).strip_prefix("declare ");
            rest.is_some_and(|rest| !rest.starts_with("namespace "))
        };
        let written = text.lines().find(is_native);
        assert_eq!(written, None, "in {folder}");
    }
    let is_inside = |inner: &str, folder: &str| inner == folder || inner.starts_with(&format!("{folder}/"));
    let mut unused = Vec::new();
    for (folder, _, natives) in modules.iter().filter(|(_, is_native, _)| *is_native) {
        let others: Vec<&String> = modules.iter().filter(|m| is_inside(&m.0, folder) && !m.1).map(|m| &m.2).collect();
        let is_used = |name: &&str| {
            let mut words = others.iter().flat_map(|text| text.split(|c: char| !c.is_alphanumeric()));
            words.any(|word| word == *name)
        };
        unused.extend(declared(natives).into_iter().filter(|name| !is_used(name)));
    }
    assert!(unused.is_empty(), "{unused:?}");
}
