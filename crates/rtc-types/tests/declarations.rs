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

/// The messages of a program, with the file of each.
fn told(files: &[(&str, &str)]) -> Vec<(usize, String)> {
    let files: Vec<File<'_>> = files.iter().map(|(name, text)| File { name, text }).collect();
    check(&files).diagnostics.into_iter().map(|d| (d.file, d.message)).collect()
}

#[test]
fn a_declared_class_of_a_source_file_needs_no_bodies_or_values() {
    let declared = "declare class A { readonly x: number; #y: number; constructor(n: number); m(): void; }\n\
        export declare class B { x: number; private constructor(); static make(): B; }\n\
        export const a: number = new A(1).x + B.make().x;\n";
    assert_eq!(told(&[("main.ts", declared)]), []);
    let written = "export class A { x: number; constructor(n: number); }\n";
    let messages: Vec<String> = told(&[("main.ts", written)]).into_iter().map(|(_, message)| message).collect();
    let missing = [
        "Property 'x' has no initializer and is not definitely assigned in the constructor.",
        "Constructor implementation is missing.",
    ];
    assert_eq!(messages, missing);
}

#[test]
fn a_name_exported_as_a_type_and_as_a_value_is_both() {
    let library = "export type Maybe<T> = { value: T } | null;\n\
        export const Maybe = { of(value: number): Maybe<number> { return { value }; } };\n\
        export const Size = 1;\nexport interface Size { width: number }\n";
    let main = "import { Maybe, Size as S } from \"./library\";\nimport type { Size } from \"./library\";\n\
        export const a: Maybe<number> = Maybe.of(1);\nexport const b: S = { width: S };\nexport const c: Size = b;\n";
    assert_eq!(told(&[("main.ts", main), ("library.ts", library)]), []);
}
