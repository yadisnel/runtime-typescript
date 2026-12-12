//! Cached declarations (007 T021, FR-008): the declaration files of the standard library and of crates are parsed
//! and checked once per toolchain version; a program checked with the cache reads them from it, its own errors are
//! the same, and the declarations' own errors come once, from the cache.

use rtc_types::declarations::{DeclarationCache, check_with};
use rtc_types::{File, check};

const LIB: &str = "export interface Point {\n  x: number;\n  y: number;\n}\nexport declare function origin(): Point;\nexport type Broken = Missing;\n";
const MAIN: &str = "import { origin, type Point } from \"rt:geo\";\nconst p: Point = origin();\nconst n: string = p.x;\nexport { p, n };\n";

fn declarations() -> Vec<File<'static>> {
    vec![File { name: "rt:geo.d.ts", text: LIB }]
}

#[test]
fn the_key_names_the_version_and_the_texts() {
    let cache = DeclarationCache::new("rt 0.1.0", &declarations());
    assert!(cache.fits("rt 0.1.0", &declarations()));
    assert!(!cache.fits("rt 0.2.0", &declarations()));
    assert!(!cache.fits("rt 0.1.0", &[File { name: "rt:geo.d.ts", text: "export {};\n" }]));
}

#[test]
fn the_declarations_errors_come_once_from_the_cache() {
    let cache = DeclarationCache::new("rt 0.1.0", &declarations());
    let codes: Vec<&str> = cache.diagnostics().iter().map(|d| d.code).collect();
    assert_eq!(codes, ["type::unknown-name"]);
}

#[test]
fn a_program_checked_with_the_cache_gets_its_own_errors_as_without_it() {
    let cache = DeclarationCache::new("rt 0.1.0", &declarations());
    let main = [File { name: "main.ts", text: MAIN }];
    let with = check_with(&main, &declarations(), &cache, "rt 0.1.0");
    assert!(with.reused);
    let mut together = declarations();
    together.extend(main);
    let without = check(&together);
    // The program's file is the last one checked together and the only one checked with the cache.
    let own: Vec<(&str, u32)> = without.diagnostics.iter().filter(|d| d.file == 1).map(|d| (d.code, d.start)).collect();
    let cached: Vec<(&str, u32)> = with.checked.diagnostics.iter().map(|d| (d.code, d.start)).collect();
    assert_eq!(cached, own);
    assert_eq!(cached.len(), 1);
}

#[test]
fn a_cache_of_another_version_is_not_read() {
    let cache = DeclarationCache::new("rt 0.1.0", &declarations());
    let main = [File { name: "main.ts", text: MAIN }];
    let with = check_with(&main, &declarations(), &cache, "rt 0.2.0");
    assert!(!with.reused);
    assert_eq!(with.checked.diagnostics.len(), 1);
}
