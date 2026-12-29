//! `type::option-undefined` (029): the value of an `Option` has a type with something else than `undefined`.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const CODE: &str = "type::option-undefined";
const RESULT: &str = "export class Some<T> {\n  readonly some = true;\n  readonly value: T;\n  \
    constructor(value: T) { this.value = value; }\n  \
    map<U>(f: (v: T) => U): Option<U> { return new Some(f(this.value)); }\n}\n\
    export class None {\n  readonly some = false;\n  map<U>(_f: (v: never) => U): Option<U> { return this; }\n}\n\
    export type Option<T> = Some<T> | None;\n\
    export const none: None = new None();\n\
    export function some<T>(v: T): Option<T> { return new Some(v); }\n";
const IMPORTS: &str = "import { none, some, Some } from \"rt:result\";\nimport type { Option } from \"rt:result\";\n";

/// The texts of `main` that are at an error of the code.
fn refused(main: &str) -> Vec<String> {
    let linked = |name, text: &'static str, imports| Linked {
        file: File { name, text },
        module: parse_file(text.as_bytes(), FileKind::Ts).program,
        imports,
    };
    let text: &'static str = Box::leak(format!("{IMPORTS}{main}").into_boxed_str());
    let modules = vec![
        linked("main.ts", text, HashMap::from([("rt:result".to_owned(), 1)])),
        linked("rt:result/mod.ts", RESULT, HashMap::new()),
    ];
    let found = check_linked(modules, "").diagnostics;
    let told = |d: &rtc_types::Diagnostic| {
        assert_eq!(d.code, CODE, "{}", d.message);
        text[d.start as usize..d.end as usize].to_owned()
    };
    found.iter().map(told).collect()
}

#[test]
fn an_option_of_undefined_is_refused_where_it_is_written() {
    assert_eq!(refused("export const a: Option<undefined> = none;\n"), ["undefined"]);
    assert_eq!(refused("export type A = Option<undefined>;\n"), ["undefined"]);
    assert_eq!(refused("export function f(x: Some<undefined> | null): void { void x; }\n"), ["undefined"]);
}

#[test]
fn an_option_of_undefined_is_refused_where_a_call_gives_it() {
    assert_eq!(refused("export const a = some(undefined);\n"), ["some(undefined)"]);
    assert_eq!(refused("export const a = new Some(undefined);\n"), ["new Some(undefined)"]);
    assert_eq!(refused("export const a = some(1).map(() => undefined);\n"), ["some(1).map(() => undefined)"]);
}

#[test]
fn the_options_of_other_types_are_accepted() {
    let accepted = "export const a: Option<string | undefined> = some<string | undefined>(\"a\");\n\
        export const b: Option<void> = some(1).map((): void => {});\n\
        export const c: Option<null> = some(null);\n\
        export const d: Option<number> = none;\n\
        type Wrapped<T> = { held: Option<T> };\n\
        export const e: Wrapped<number> = { held: some(1) };\n";
    assert_eq!(refused(accepted), Vec::<String>::new());
}

#[test]
fn another_type_of_that_name_is_accepted() {
    let own = "type Maybe<T> = { some: true; value: T } | { some: false };\n\
        export const a: Maybe<undefined> = { some: false };\n";
    assert_eq!(refused(own), Vec::<String>::new());
}
