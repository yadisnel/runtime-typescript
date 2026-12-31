//! The server functions of a program: which exports of its `*.server.ts` files have a URL, and their names in
//! it.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::ir::{FunctionKind, ServerFunction};
use rtc_types::{ANSWERS, Checked, FUNCTIONS, File, Linked, check_linked};
use rtc_types::{WireForm, WirePart};

/// The types of the numbers of rt.
const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");
/// What `std/http/fn/` has, as far as the checker looks at it.
const LIBRARY: &str = "export abstract class Called { name$ = \"\"; }
export interface Coder<I, O> {
  nothing: () => I;
  isOptional: boolean;
  reads: (text: string) => I;
  fields?: (names: readonly string[], values: readonly string[]) => I;
  writes: (output: O) => string | undefined;
  returns?: (text: string) => O;
}
export class Wire<I, O> { coder: Coder<I, O> | undefined = undefined; }
export class Query<I, O> extends Called {
  readonly wire$ = new Wire<I, O>();
  constructor(readonly run: (input: I) => O) { super(); }
  call(input: I): O { return this.run(input); }
}
export class Action<I, O> extends Called {
  readonly wire$ = new Wire<I, O>();
  constructor(readonly run: (input: I) => O) { super(); }
}
export class FormAction<I, O> extends Called {
  readonly wire$ = new Wire<I, O>();
  constructor(readonly run: (input: I) => O) { super(); }
}
export class Task<I> { constructor(readonly run: (input: I) => void) {} }
export function query<I, O>(run: (input: I) => O): Query<I, O> { return new Query(run); }
export function action<I, O>(run: (input: I) => O): Action<I, O> { return new Action(run); }
export function formAction<I, O>(run: (input: I) => O): FormAction<I, O> { return new FormAction(run); }
export function task<I>(run: (input: I) => void): Task<I> { return new Task(run); }
export interface Exported { readonly name: string; readonly label: string; readonly of: Called }
export function withFunctions<A>(all: readonly Exported[], app: A): A {
  if (all.length === 0) { throw new Error(); }
  return app;
}
export type Special = \"NaN\" | \"Infinity\" | \"-Infinity\" | \"-0\";
export type LongText = string;
export type UnsignedText = string;
export type BigText = string;
export type DecimalText = string;
export type UrlText = string;
export type BytesText = string;
export class HashMap<K, V> { constructor(readonly entries: readonly [K, V][]) {} }
export class HashSet<V> { constructor(readonly entries: readonly V[]) {} }
export class decimal { constructor(readonly text: string) {} }
export declare function same<T, U>(value: T): U;
export declare function held<T>(value: T): T;
export declare function heldLong<T>(text: string): T;
export declare function isList(value: unknown): value is readonly unknown[];
export declare function wireOf<W>(text: string): W;
export declare function textIn<W>(value: W): string;
export declare function madeOfTexts<T>(names: readonly string[], values: readonly string[]): T;
export declare function readNumber(value: number | Special): number;
export declare function writeNumber(value: number): number | Special;
export declare function readSingle(value: f32 | Special): f32;
export declare function writeSingle(value: f32): number | Special;
export declare function readLong(text: string): i64;
export declare function readUnsigned(text: string): u64;
export declare function readBig(text: string): bigint;
export declare function writeLong(value: i64): string;
export declare function writeUnsigned(value: u64): string;
export declare function writeBig(value: bigint): string;
export declare function absent<W>(): W;
export declare function readDecimal(text: string): decimal;
export declare function writeDecimal(value: decimal): string;
export declare function readDate(value: number | null): Date;
export declare function writeDate(value: Date): number | null;
export declare function readUrl(text: string): URL;
export declare function writeUrl(value: URL): string;
export declare function readBytes(text: string): Uint8Array<ArrayBuffer>;
export declare function writeBytes(value: Uint8Array): string;
";
const MAIN: &str = "import \"./likes.server.ts\";\nexport default { fetch: (req: Request) => new Response(req.url) };";

/// Checks a program with the application `main` and the file `name` with the text `server`.
fn check_program(main: &str, name: &str, server: &str) -> Checked {
    let library = "rt:http/functions";
    let linked = |name, text, imports: Vec<(&str, usize)>| Linked {
        file: File { name, text },
        module: parse_file(str::as_bytes(text), FileKind::Ts).program,
        imports: imports.into_iter().map(|(specifier, at)| (specifier.to_owned(), at)).collect::<HashMap<_, _>>(),
    };
    let program = vec![
        linked("main.ts", main, vec![("./likes.server.ts", 1)]),
        linked(name, server, vec![(library, 2)]),
        linked(ANSWERS, LIBRARY, Vec::new()),
    ];
    check_linked(program, ENVIRONMENT)
}

fn functions(name: &str, server: &str) -> Vec<ServerFunction> {
    let server = format!("import {{ action, formAction, query, task }} from \"rt:http/functions\";\n{server}");
    let checked = check_program(MAIN, name, &server);
    assert_eq!(checked.diagnostics, [], "{server}");
    checked.link().program.functions.map(|functions| functions.all).unwrap_or_default()
}

/// The name of the only function of `server`, in the file `likes.server.ts`.
fn name_of(server: &str) -> String {
    let [found] = &functions("likes.server.ts", server)[..] else { panic!("one function: {server}") };
    found.name.clone()
}

#[test]
fn the_exports_that_the_library_made_have_a_url() {
    let server = "export const save = action((id: i32) => id > 1);
export const list = query((text: string) => [text]);
export const join = formAction((name: string) => name);
export const later = task((_: string) => {});
const own = query((id: i32) => id);
export const other = 1;
export function helper(): number { return own.call(1) + other; }
const wrapped = <I, O>(run: (input: I) => O) => action(run);
const last = wrapped((text: string) => text);
export { last as renamed };
export default query((id: i32) => id);";
    let found = functions("likes.server.ts", server);
    let shown: Vec<(&str, FunctionKind)> = found.iter().map(|one| (one.export.as_str(), one.kind)).collect();
    let (query, action) = (FunctionKind::Query, FunctionKind::Action);
    assert_eq!(
        shown,
        [("default", query), ("join", FunctionKind::Form), ("list", query), ("renamed", action), ("save", action)]
    );
}

#[test]
fn the_types_of_a_function_have_no_names_that_the_program_does_not_write() {
    let text = "import { query } from 'rt:http/functions';
        export const total = query((input: { after: i64; all: i64[] }) => ({ sum: input.after }));
";
    let checked = check_program(MAIN, "likes.server.ts", text);
    let program = checked.program;
    let [total] = &program.functions.expect("functions").all[..] else { panic!("one function") };
    let shown = [total.input, total.output].map(|ty| program.types.display(ty));
    assert_eq!(shown, ["{ after: i64; all: i64[]; }", "{ sum: i64; }"]);
}

#[test]
fn only_the_files_of_the_server_have_functions() {
    let server = "export const list = query((text: string) => text);";
    assert_eq!(functions("likes.server.ts", server).len(), 1);
    assert_eq!(functions("likes.ts", server), []);
}

#[test]
fn the_server_calls_the_functions_before_the_application() {
    let server = "import { query } from \"rt:http/functions\";\nexport const list = query((text: string) => text);";
    let checked = check_program(MAIN, "likes.server.ts", server);
    assert_eq!(checked.diagnostics, []);
    let program = checked.link().program;
    let written = program.functions.as_ref().expect("the functions");
    let name = &written.all[0].name;
    let entry = format!("{{ name: \"{name}\", label: \"likes.server.ts#list\", of: f0 }}");
    assert!(written.text.contains(&entry), "{}", written.text);
    let place = |name: &str| program.modules.iter().position(|module| module.name == name).expect("the module");
    assert!(program.modules[place("rt:application.ts")].imports.contains(&program.modules[place(FUNCTIONS)].file));
    assert!(place(FUNCTIONS) < place("rt:application.ts"));
}

#[test]
fn the_browser_has_the_same_forms_without_an_application() {
    let server = "import { query } from \"rt:http/functions\";
export const list = query((page: { after: i64; tags: string[] }) => ({ next: page.after }));";
    let [with, without] = [MAIN, "import \"./likes.server.ts\";"].map(|main| {
        let checked = check_program(main, "likes.server.ts", server);
        assert_eq!(checked.diagnostics, [], "{main}");
        checked.link().program.callable
    });
    assert!(!with.forms.is_empty());
    assert_eq!(without.forms, with.forms);
    let sent = |all: &[ServerFunction]| -> Vec<(WireForm, WireForm)> {
        all.iter().map(|one| (one.input_form.clone(), one.output_form.clone())).collect()
    };
    assert_eq!(sent(&without.all), sent(&with.all));
}

#[test]
fn a_program_without_an_application_serves_no_functions() {
    let server = "import { query } from \"rt:http/functions\";\nexport const list = query((text: string) => text);";
    for main in ["import \"./likes.server.ts\";", "import \"./likes.server.ts\";\nexport default 1;"] {
        let checked = check_program(main, "likes.server.ts", server);
        assert_eq!(checked.diagnostics, [], "{main}");
        let program = checked.link().program;
        assert!(program.functions.is_none(), "{main}");
        assert!(program.modules.iter().all(|module| module.name != FUNCTIONS), "{main}");
    }
}

/// The program of a test, or a file that is checked alone, has none.
#[test]
fn the_browser_can_call_the_functions_of_a_program_without_an_application() {
    let server = "import { query } from \"rt:http/functions\";\nexport const list = query((text: string) => text);\n\
                  export const LIMIT = 10;\n";
    let application = check_program(MAIN, "likes.server.ts", server).program;
    let alone = check_program("import \"./likes.server.ts\";\nexport {};", "likes.server.ts", server).program;
    assert!(application.functions.is_some() && alone.functions.is_none());
    let names = |program: &rtc_types::ir::Program| -> Vec<(String, String)> {
        program.callable.all.iter().map(|one| (one.export.clone(), one.name.clone())).collect()
    };
    assert_eq!(names(&alone), names(&application));
    assert_eq!(alone.callable.all.iter().map(|one| one.export.as_str()).collect::<Vec<_>>(), ["list"]);
}

/// The program that `rt test` writes: a module of it gives the application to the tests, and the functions go between them,
/// with the names that the same program has when it is built.
#[test]
fn the_tests_of_a_program_have_its_functions() {
    let server = "import { query } from \"rt:http/functions\";\nexport const list = query((text: string) => text);";
    let application = "import { host } from \"rt:test/host\";\nimport \"./likes.server.ts\";\nhost(() => 1);";
    let library = "import type { Exported } from \"rt:http/functions\";\nexport type Open = () => number;
export function host(open: Open, all: readonly Exported[] = []): void { all.at(open()); }";
    let linked = |name, text, imports: Vec<(&str, usize)>| Linked {
        file: File { name, text },
        module: parse_file(str::as_bytes(text), FileKind::Ts).program,
        imports: imports.into_iter().map(|(specifier, at)| (specifier.to_owned(), at)).collect::<HashMap<_, _>>(),
    };
    let main = "import \"./application.ts\";\nimport \"./a.test.ts\";";
    let program = vec![
        linked("run:.rt/test/main.ts", main, vec![("./application.ts", 1), ("./a.test.ts", 5)]),
        linked(".rt/test/application.ts", application, vec![("rt:test/host", 3), ("./likes.server.ts", 2)]),
        linked("likes.server.ts", server, vec![("rt:http/functions", 4)]),
        linked("rt:test/host.ts", library, vec![("rt:http/functions", 4)]),
        linked(ANSWERS, LIBRARY, Vec::new()),
        linked(
            "a.test.ts",
            "import { list } from \"./likes.server.ts\";\nlist.call(\"\");",
            vec![("./likes.server.ts", 2)],
        ),
    ];
    let checked = check_linked(program, ENVIRONMENT);
    assert_eq!(checked.diagnostics, []);
    let program = checked.link().program;
    let written = program.functions.as_ref().expect("the functions");
    let built = check_program(MAIN, "likes.server.ts", server).link().program.functions.expect("those of the build");
    assert_eq!(written.all[0].name, built.all[0].name);
    assert_eq!(program.callable.all[0].name, built.all[0].name);
    assert!(written.text.contains("f0.wire$.coder = {"), "{}", written.text);
    let place = |name: &str| program.modules.iter().position(|module| module.name == name).expect("the module");
    let order = ["likes.server.ts", FUNCTIONS, ".rt/test/application.ts", "a.test.ts"].map(place);
    assert!(order.is_sorted(), "{order:?}");
}

#[test]
fn a_name_is_a_hash_in_base_32() {
    let name = name_of("export const list = query((text: string) => text);");
    assert_eq!(name.len(), 13, "{name}");
    assert!(name.bytes().all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte)), "{name}");
}

/// What changes nothing of the data of a function keeps its name, so that the clients of an older executable still call it.
#[test]
fn a_function_that_does_not_change_keeps_its_name() {
    let same = [
        "interface Item { id: i32; tag?: \"a\" | \"b\"; inside: Item[] }
         export const list = query((item: Item) => item.id);",
        "type Other = \"b\" | \"a\";\nconst before = \"b\";
         interface Entry { inside: Entry[]; tag?: Other; readonly id: i32 }
         export const list = query((entry: Entry) => before.length > 9 ? 1 : entry.id);",
    ];
    assert_eq!(name_of(same[0]), name_of(same[1]));
}

#[test]
fn another_signature_or_another_place_is_another_name() {
    let base = "export const list = query((_: string): i32 => 1);";
    let others = [
        "export const lists = query((_: string): i32 => 1);",
        "export const list = query((_: string): i64 => 1);",
        "export const list = query((_: string | null): i32 => 1);",
        "export const list = query((_: string): Date => new Date());",
        "export const list = query((_: string): Map<string, i32> => new Map());",
        "export const list = query((_: string): Map<string, i64> => new Map());",
        "export const list = query((_: string): { a: i32 } => ({ a: 1 }));",
        "export const list = query((_: string): { a?: i32 } => ({ a: 1 }));",
    ];
    let mut names: Vec<String> = others.iter().copied().chain([base]).map(name_of).collect();
    names.extend(functions("other.server.ts", base).into_iter().map(|found| found.name));
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all);
}

/// The code of the values of the only function of `server`.
fn code_of(server: &str) -> String {
    let server = format!("import {{ action, formAction, query }} from \"rt:http/functions\";\n{server}");
    let checked = check_program(MAIN, "likes.server.ts", &server);
    assert_eq!(checked.diagnostics, [], "{server}");
    let text = checked.link().program.functions.expect("the functions").text;
    let (_, code) = text.split_once("from \"rt:http/functions\";\n\n").expect("the code");
    code.split_once("\nconst ALL").expect("the end of the code").0.to_owned()
}

/// What JSON has as it is goes without a function (`contracts/wire.md`).
#[test]
fn a_plain_type_has_no_code_of_its_own() {
    let code = code_of(
        "interface Item { id: i32; tag?: \"a\" | \"b\"; inside: Item[] }
         export const list = action((item: Item) => item.inside);",
    );
    let coder = "f0.wire$.coder = {
  isOptional: false,
  nothing: () => absent(),
  reads: (text) => wireOf(text),
  writes: (output) => textIn(output),
};
";
    assert_eq!(code.trim(), coder.trim());
}

/// A type that has itself inside has one function, which calls itself.
#[test]
fn a_type_with_numbers_has_a_function_for_each_way() {
    let code = code_of(
        "interface Tree { weight: number; children: Tree[] }
         export const list = query((tree: Tree): Tree | undefined => tree);",
    );
    for part in [
        "interface R0 { \"weight\": number | Special; \"children\": R1 }",
        "function r0(v: R0): V0 {",
        "\"weight\": readNumber(v.weight), \"children\": r1(v.children)",
        "return v.map((one): V0 => r0(one));",
        "reads: (text) => r0(wireOf<R0>(text))",
        "writes: (output) => output === undefined ? undefined : textIn<",
    ] {
        assert!(code.contains(part), "{part}\n{code}");
    }
}

/// Every type of the table of `contracts/wire.md` has code that the checker takes.
#[test]
fn the_code_of_every_type_is_right() {
    let types = [
        "number",
        "f32",
        "bigint",
        "i64 | null",
        "Date | null",
        "Date | string | i64[] | boolean",
        "Date | number | string",
        "number | \"auto\"",
        "[string, Date, undefined]",
        "(u64 | undefined)[]",
        "(Date | null | undefined)[]",
        "Map<string, i64>",
        "ReadonlyMap<string, Date[]>",
        "Set<Date>",
        "URL",
        "Uint8Array",
        "{ kind: \"a\"; at: Date } | { kind: \"b\" | \"c\"; size: i32 }",
        "{ kind: \"a\"; at: Date } | readonly number[] | null",
        "{ \"a b\"?: number; c: Date | undefined; d?: undefined }",
        "{ color: Color; at: Date }",
        "number & { readonly __min?: 1 }",
        "i64 & { readonly __min?: 1 }",
        "Date[] & { readonly __minLength?: 1 }",
    ];
    for ty in types {
        let code = code_of(&format!(
            "export enum Color {{ Red = \"red\", Blue = \"blue\" }}
             export const list = formAction((value: {ty}): {ty} => value);"
        ));
        assert!(code.contains("returns: "), "{ty}\n{code}");
    }
}

/// The members of a union whose JSON is the same go with their place.
#[test]
fn a_union_that_json_does_not_tell_apart_says_its_member() {
    let code = code_of("export const list = query((value: Date | null) => value === null);");
    assert!(
        code.contains("[0, number | null] | [1, null]") || code.contains("[0, null] | [1, number | null]"),
        "{code}"
    );
}

/// The forms of the output of the only function of `server`, whose type is `ty`.
fn forms_of(ty: &str) -> (WireForm, Vec<WireForm>) {
    let server = format!(
        "import {{ query }} from \"rt:http/functions\";\nexport const list = query((value: {ty}): {ty} => value);"
    );
    let checked = check_program(MAIN, "likes.server.ts", &server);
    assert_eq!(checked.diagnostics, [], "{server}");
    let functions = checked.link().program.functions.expect("the functions");
    assert_eq!(functions.all[0].input_form, functions.all[0].output_form);
    (functions.all[0].output_form.clone(), functions.forms)
}

/// The browser gets the forms that the code of the server has.
#[test]
fn a_function_has_the_forms_of_its_values() {
    let part = |form: WireForm| WirePart { form, may_miss: false, has_null: false };
    assert_eq!(forms_of("{ a: string; b?: i32[] }"), (WireForm::Same, Vec::new()));
    assert_eq!(forms_of("i64 & { readonly __min?: 1 }").0, WireForm::Scalar("i64"));
    let (whole, all) = forms_of("{ name: string & { readonly __minLength?: 2 }; at?: Date; all: number[] }");
    assert_eq!(whole, WireForm::At(0));
    let at = WirePart { may_miss: true, ..part(WireForm::Scalar("Date")) };
    let object = vec![("at".to_owned(), at), ("all".to_owned(), part(WireForm::At(1)))];
    assert_eq!(all, [WireForm::Object(object), WireForm::List(Box::new(part(WireForm::Scalar("number"))))]);
    let (_, all) = forms_of("Date | null");
    assert!(matches!(&all[..], [WireForm::Union { is_alone: false, members }] if members.len() == 2), "{all:?}");
    let (_, all) = forms_of("{ kind: \"a\"; at: Date } | { kind: \"b\"; size: i32 } | null");
    let Some(WireForm::Union { is_alone: true, members }) = all.first() else { panic!("{all:?}") };
    let marks: Vec<Option<&str>> =
        members.iter().map(|member| member.mark.as_ref().map(|(name, _)| name.as_str())).collect();
    assert_eq!(marks, [None, Some("kind"), Some("kind")]);
}

#[test]
fn a_type_without_a_form_is_an_error() {
    let cases = [
        ("(_: string) => () => 1", "The output of 'list' has no form in JSON: its type is '() => number'."),
        ("(_: { a: { b: symbol }[] }) => 1", "'a.b' in the input of 'list' has no form in JSON: its type is 'symbol'."),
        ("(_: string) => new Own()", "The output of 'list' has no form in JSON: its type is 'Own'."),
        (
            "(_: { a: Date } | { b: Date }) => 1",
            "The input of 'list' has no form in JSON: its type is '{ a: Date; } | { b: Date; }'.",
        ),
    ];
    for (function, message) in cases {
        let server = format!(
            "import {{ query }} from \"rt:http/functions\";\nexport class Own {{ a = 1; }}\nexport const list = query({function});"
        );
        let checked = check_program(MAIN, "likes.server.ts", &server);
        let found: Vec<(&str, &str, &str)> = checked
            .diagnostics
            .iter()
            .map(|found| (found.code, found.message.as_str(), &server[found.start as usize..found.end as usize]))
            .collect();
        assert_eq!(found, [("fn::not-serializable", message, "list")]);
    }
}
