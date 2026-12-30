//! `core::not-sendable` (030 FR-003, FR-006): what a function of another core captures and returns has a copy.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const CODE: &str = "core::not-sendable";
const SENDABLE: &str = "export type Sendable = string | number | bigint | boolean | null | undefined | void | object \
    | Map<Sendable, Sendable> | Set<Sendable>;\n";
const SMP: &str = "import type { Sendable } from \"sendable\";\n\
    export async function submitTo<T extends Sendable>(core: number, f: () => T | Promise<T>): Promise<T> \
    { return f(); }\n\
    export async function mapCores<T extends Sendable>(f: () => T | Promise<T>): Promise<T[]> { return [await f()]; }\n\
    export function channel<T extends Sendable>(name: string): T[] { return []; }\n";
const LOCK: &str = "export class Lock { private open = true; isOpen(): boolean { return this.open; } }\n";
const TREE: &str = "export class Tree<T> { constructor(private readonly items: T[], \
    private readonly order?: (a: T, b: T) => number) {} \
    first(): T | undefined { return this.order === undefined ? undefined : this.items[0]; } }\n";
const IMPORTS: &str = "import { submitTo, mapCores, channel } from \"smp\";\nimport { Lock } from \"lock\";\n\
    import { Tree } from \"tree\";\n\
    import type { Sendable } from \"sendable\";\n";

/// The texts of `main` that are at an error of the code, with their messages.
fn refused(main: &str) -> Vec<(String, String)> {
    let linked = |name, text: &'static str, imports| Linked {
        file: File { name, text },
        module: parse_file(text.as_bytes(), FileKind::Ts).program,
        imports,
    };
    let text: &'static str = Box::leak(format!("{IMPORTS}{main}").into_boxed_str());
    let sendable = || HashMap::from([("sendable".to_owned(), 3)]);
    let mut imports = sendable();
    imports.extend([("smp".to_owned(), 1), ("lock".to_owned(), 2), ("tree".to_owned(), 4)]);
    let modules = vec![
        linked("main.ts", text, imports),
        linked("rt:core/smp.ts", SMP, sendable()),
        linked("rt:sync/lock.ts", LOCK, HashMap::new()),
        linked("rt:core/sendable.ts", SENDABLE, HashMap::new()),
        linked("rt:collections/tree.ts", TREE, HashMap::new()),
    ];
    let found = check_linked(modules, "").diagnostics;
    found
        .iter()
        .map(|d| {
            assert_eq!(d.code, CODE, "{}", d.message);
            (text[d.start as usize..d.end as usize].to_owned(), d.message.clone())
        })
        .collect()
}

/// What is at the errors of a function with the parameter `value: ty` that another core reads, after `before`.
fn sent(before: &str, ty: &str) -> Vec<String> {
    let main = format!(
        "{before}\nexport async function send(value: {ty}): Promise<void> {{\n  \
         await submitTo(1, () => {{ [value]; }});\n}}\n"
    );
    refused(&main).into_iter().map(|(text, _)| text).collect()
}

const TYPES: &str = "class Point { #norm = 1; constructor(readonly x: number) {} norm(): number { return this.#norm; } }\n\
    class Sorted { constructor(private readonly order?: () => void) {} run(): void { this.order?.(); } }\n\
    class Button { onClick: () => void = () => {}; }\n\
    type Chain = { value: string; next: Chain | null };\n\
    enum Color { Red, Green }\n";

#[test]
fn the_types_with_a_copy() {
    for ty in [
        "string",
        "number",
        "bigint | null",
        "\"a\" | 1 | undefined",
        "Color",
        "readonly string[]",
        "[string, { x?: number }]",
        "Chain",
        "Point",
        "Map<string, Point[]>",
        "Set<number>",
        "Date",
        "Uint8Array",
        "Error",
        "Tree<number>",
    ] {
        assert_eq!(sent(TYPES, ty), Vec::<String>::new(), "{ty}");
    }
}

#[test]
fn the_types_without_a_copy() {
    for ty in [
        "() => void",
        "Promise<number>",
        "symbol",
        "unknown",
        "object",
        "Lock",
        "Button",
        "Sorted",
        "string | (() => void)",
        "{ a: { run(): void } }",
        "Map<string, () => void>",
        "Lock[]",
        "Tree<() => void>",
        "WeakMap<object, string>",
        "typeof Point",
    ] {
        assert_eq!(sent(TYPES, ty), ["value"], "{ty}");
    }
}

#[test]
fn a_collection_made_by_its_constructor_has_the_copy_of_its_type() {
    let send = |made: &str| {
        refused(&format!(
            "export async function send(work: () => void): Promise<void> {{\n  const value = {made};\n  work();\n  \
             await submitTo(1, () => {{ [value]; }});\n}}\n"
        ))
        .len()
    };
    for made in
        ["new Set<number>()", "new Set([\"a\"])", "new Map<string, Set<number>>()", "new Map([[1, new Date()]])"]
    {
        assert_eq!(send(made), 0, "{made}");
    }
    for made in ["new Set([work])", "new Map([[1, work]])"] {
        assert_eq!(send(made), 1, "{made}");
    }
}

#[test]
fn the_message_names_the_variable_and_its_type() {
    let main = "export async function run(lock: Lock): Promise<boolean> { return submitTo(1, () => lock.isOpen()); }\n";
    let message = "'lock' cannot go to another core: its type is 'Lock'.".to_owned();
    assert_eq!(refused(main), [("lock".to_owned(), message)]);
}

#[test]
fn what_each_core_has_is_not_captured() {
    let main = "const lock = new Lock();\nfunction work(): boolean { return lock.isOpen(); }\n\
        export async function run(): Promise<void> {\n  \
        await mapCores(() => { const inner = new Lock(); const read = () => inner.isOpen(); return lock.isOpen() && read(); });\n  \
        await mapCores(work);\n}\n";
    assert_eq!(refused(main), []);
}

#[test]
fn a_function_whose_captures_are_not_known_is_refused() {
    let main = "export async function run(work: () => number): Promise<void> { await mapCores(work); }\n";
    let found: Vec<String> = refused(main).into_iter().map(|(text, _)| text).collect();
    assert_eq!(found, ["work"]);
}

#[test]
fn this_is_captured_by_an_arrow() {
    let main = "class Service {\n  readonly lock = new Lock();\n  name = \"a\";\n  \
        async run(): Promise<string> { return submitTo(1, () => this.name); }\n}\nexport const service = new Service();\n";
    let found: Vec<String> = refused(main).into_iter().map(|(text, _)| text).collect();
    assert_eq!(found, ["this"]);
}

#[test]
fn results_and_messages_have_a_copy() {
    let result = "export async function run(): Promise<void> { await mapCores(() => () => 1); }\n";
    assert_eq!(refused(result).len(), 1);
    assert_eq!(refused("export const news = channel<{ lock: Lock }>(\"news\");\n").len(), 1);
    assert_eq!(refused("export const news = channel<{ text: string }>(\"news\");\n"), []);
}

#[test]
fn a_type_parameter_is_sendable_when_it_says_so() {
    let with = |limit: &str| {
        format!(
            "export async function run<T{limit}>(value: T): Promise<void> {{ await mapCores(() => {{ [value]; }}); }}\n"
        )
    };
    assert_eq!(refused(&with(" extends Sendable")), []);
    assert_eq!(refused(&with("")).len(), 1);
}
