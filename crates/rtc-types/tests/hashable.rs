//! `type::not-hashable` (023 FR-003): the type of a key of `HashMap` or of a value of `HashSet` says when two are the
//! same.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const CODE: &str = "type::not-hashable";
const HASHING: &str = "export interface Hasher { writeString(s: string): void; }\n\
    export interface Hashable { hash(h: Hasher): void; equals(other: this): boolean; }\n";
const MAP: &str = "export class HashMap<K, V> {\n  size = 0;\n  set(k: K, v: V): V { return v; }\n  \
    static withCapacity<K, V>(capacity: number): HashMap<K, V> { return new HashMap<K, V>(); }\n}\n";
const SET: &str =
    "export class HashSet<T> {\n  constructor(values?: readonly T[]) {}\n  has(v: T): boolean { return true; }\n}\n";
const IMPORTS: &str = "import { HashMap } from \"map\";\nimport { HashSet } from \"set\";\n\
    import type { Hasher } from \"hashing\";\n";

/// The texts of `main` that are at an error of the code.
fn refused(main: &str) -> Vec<String> {
    let linked = |name, text: &'static str, imports| Linked {
        file: File { name, text },
        module: parse_file(text.as_bytes(), FileKind::Ts).program,
        imports,
    };
    let text: &'static str = Box::leak(format!("{IMPORTS}{main}").into_boxed_str());
    let imports = HashMap::from([("map", 1), ("set", 2), ("hashing", 3)].map(|(name, file)| (name.to_owned(), file)));
    let modules = vec![
        linked("main.ts", text, imports),
        linked("rt:collections/structures/hashmap.ts", MAP, HashMap::new()),
        linked("rt:collections/structures/hashset.ts", SET, HashMap::new()),
        linked("rt:collections/structures/hashing.ts", HASHING, HashMap::new()),
    ];
    let found = check_linked(modules, "").diagnostics;
    let found = found.iter().filter(|d| d.start as usize >= IMPORTS.len());
    found
        .map(|d| {
            assert_eq!(d.code, CODE, "{}", d.message);
            text[d.start as usize..d.end as usize].to_owned()
        })
        .collect()
}

/// Whether `ty` is the type of a key, after the declarations `before`.
fn is_key(before: &str, ty: &str) -> bool {
    let found = refused(&format!("{before}\nexport const set = new HashSet<{ty}>();\n"));
    assert!(found.is_empty() || found == [ty], "{found:?}");
    found.is_empty()
}

const CLASSES: &str = "class Plain { x = 1; }\n\
    class Own { next: Own | null = null; hash(h: Hasher): void {} equals(other: Own): boolean { return true; } }\n\
    class Other { y = 1; hash(h: Hasher): void {} equals(other: Other): boolean { return true; } }\n\
    class Wrong { hash(h: number): void {} equals(other: Wrong): boolean { return true; } }\n\
    type Chain = { value: string; next: Chain | null };\n\
    type Growing<T> = { value: T; next: Growing<[T]> | null };\n\
    enum Color { Red, Green }\n";

#[test]
fn the_types_that_are_keys() {
    for ty in [
        "string",
        "number",
        "boolean",
        "bigint",
        "symbol",
        "null",
        "undefined",
        "\"a\" | 1",
        "Color",
        "[string, number]",
        "readonly [string, [number]]",
        "{ x: number; y?: string }",
        "{ a: { b: [string] } }",
        "{ kind: \"a\"; x: number } | { kind: \"b\"; y: number }",
        "Own",
        "Own | null",
        "{ own: Own }",
        "Own | [string]",
        "string & { readonly tag: \"id\" }",
    ] {
        assert!(is_key(CLASSES, ty), "{ty}");
    }
}

#[test]
fn the_types_that_are_not() {
    for ty in [
        "unknown",
        "object",
        "{}",
        "string[]",
        "() => void",
        "{ run(): void }",
        "Plain",
        "Wrong",
        "Chain",
        "Growing<string>",
        "{ list: string[] }",
        "[Plain]",
        "string | Plain",
        "Own | Other",
        "Own | { x: number }",
        "Record<string, number>",
        "[string, ...number[]]",
        "Date",
    ] {
        assert!(!is_key(CLASSES, ty), "{ty}");
    }
}

#[test]
fn each_way_to_make_one_is_checked() {
    assert_eq!(refused("export const map = new HashMap<string[], number>();\n"), ["string[]"]);
    assert_eq!(refused("export const map = HashMap.withCapacity<string[], number>(1);\n"), ["string[]"]);
    assert_eq!(refused("export const set = new HashSet([[\"a\"], [\"b\"]]);\n"), ["new HashSet([[\"a\"], [\"b\"]])"]);
    // The values may have any type, and so may the type parameter of a function.
    assert!(refused("export const map = new HashMap<string, string[]>();\n").is_empty());
    assert!(refused("export function made<T>(): HashSet<T> { return new HashSet<T>(); }\n").is_empty());
    let limited = "export function made<T extends object>(): HashSet<T> { return new HashSet<T>(); }\n";
    assert_eq!(refused(limited), ["T"]);
}
