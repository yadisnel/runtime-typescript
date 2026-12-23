//! The rules of the native functions of `std/` (008): each one has its own.

use rtc_analysis::natives::{OPAQUE, function};

/// The names a `native.ts` declares.
fn declared(text: &str) -> Vec<&str> {
    let names = text.lines().filter_map(|line| line.strip_prefix("export declare function "));
    names.filter_map(|line| line.split(['<', '(']).next()).collect()
}

#[test]
fn every_native_function_of_the_library_has_a_rule() {
    let library = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    let modules = std::fs::read_dir(library).expect("the library").map(|entry| entry.expect("a module").path());
    let files = modules.map(|module| module.join("native.ts")).filter(|file| file.is_file());
    let texts: Vec<String> = files.map(|file| std::fs::read_to_string(file).expect("a file")).collect();
    let names: Vec<&str> = texts.iter().flat_map(|text| declared(text)).collect();
    assert!(names.contains(&"elementAt") && names.contains(&"textOf"), "{names:?}");
    let opaque: Vec<&&str> = names.iter().filter(|name| function(name) == OPAQUE).collect();
    assert!(opaque.is_empty(), "{opaque:?}");
}
