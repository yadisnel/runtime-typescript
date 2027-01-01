//! The strict-mode rules on the strict suite: each rejected program gets its
//! `strict::<name>` diagnostic where its `.expected` puts it, with its message and the label under the carets, and no
//! type error; its `.fixed` program and every accepted program get no strict-mode diagnostic.

use std::path::{Path, PathBuf};

use rtc_syntax::source_map::LineIndex;
use rtc_types::{File, check};

fn suite(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/strict").join(folder)
}

/// The files of a program: `<name>.ts` as `main.ts`, or every file of the folder `<name>`.
fn program(path: &Path) -> Vec<(String, String)> {
    if path.is_dir() {
        let mut files: Vec<(String, String)> = std::fs::read_dir(path)
            .expect("the program's folder")
            .map(|e| e.expect("an entry").path())
            .map(|p| {
                let name = p.file_name().expect("a name").to_string_lossy().into_owned();
                (name, std::fs::read_to_string(&p).expect("a file"))
            })
            .collect();
        files.sort();
        files
    } else {
        vec![("main.ts".to_owned(), std::fs::read_to_string(path).expect("a program"))]
    }
}

/// What a `.expected` file says: the code, the file, line and column, the caret width, the message and the label.
struct Expected {
    code: String,
    file: String,
    line: u32,
    column: u32,
    width: u32,
    message: String,
    label: String,
}

fn expected(text: &str) -> Expected {
    let lines: Vec<&str> = text.lines().collect();
    let head = lines[0].strip_prefix("error[").expect("an error");
    let (code, message) = head.split_once("]: ").expect("a code and a message");
    let place = lines[1].trim_start().strip_prefix("--> src/").expect("a place");
    let parts: Vec<&str> = place.split(':').collect();
    let carets = lines[4].split_once(" | ").expect("a caret line").1;
    let start = carets.find('^').expect("carets");
    let width = carets[start..].chars().take_while(|c| *c == '^').count();
    let label = carets[start + width..].trim_start().to_owned();
    Expected {
        code: code.to_owned(),
        file: parts[0].to_owned(),
        line: parts[1].parse().expect("a line"),
        column: parts[2].parse().expect("a column"),
        width: u32::try_from(width).expect("a width"),
        message: message.to_owned(),
        label,
    }
}

/// The diagnostics of a program as (code, file, line, column, width, message, label).
fn diagnostics(files: &[(String, String)]) -> Vec<(String, String, u32, u32, u32, String, String)> {
    let inputs: Vec<File<'_>> = files.iter().map(|(n, t)| File { name: n, text: t }).collect();
    check(&inputs)
        .diagnostics
        .into_iter()
        .map(|d| {
            let (name, text) = &files[d.file];
            let at = LineIndex::new(text).position(d.start);
            let width = text[d.start as usize..d.end as usize].chars().count();
            (d.code.to_owned(), name.clone(), at.line, at.column, u32::try_from(width).expect("w"), d.message, d.label)
        })
        .collect()
}

fn rejected_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(suite("rejected"))
        .expect("the rejected folder")
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".expected").map(str::to_owned))
        // `numeric.rs` checks the programs of the `num::` codes, which need the names of the environment.
        .filter(|name| !name.starts_with("num-"))
        .collect();
    names.sort();
    names
}

/// The program of a rejected name, and its fixed form.
fn rejected_paths(name: &str) -> (PathBuf, PathBuf) {
    let dir = suite("rejected");
    let program = if dir.join(name).is_dir() { dir.join(name) } else { dir.join(format!("{name}.ts")) };
    let fixed = if dir.join(format!("{name}.fixed")).is_dir() {
        dir.join(format!("{name}.fixed"))
    } else {
        dir.join(format!("{name}.fixed.ts"))
    };
    (program, fixed)
}

#[test]
fn each_rejected_program_gets_its_diagnostic_where_the_suite_expects_it() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for name in rejected_names() {
        checked += 1;
        let (path, _) = rejected_paths(&name);
        let want = expected(&std::fs::read_to_string(suite("rejected").join(format!("{name}.expected"))).expect("e"));
        let got = diagnostics(&program(&path));
        let type_errors: Vec<_> = got.iter().filter(|d| d.0.starts_with("type::")).collect();
        if !type_errors.is_empty() {
            failures.push(format!("{name}: type errors {type_errors:?}"));
            continue;
        }
        let strict: Vec<_> = got.iter().filter(|d| d.0.starts_with("strict::")).collect();
        let first = strict.iter().find(|d| d.0 == want.code);
        let fits = first.is_some_and(|d| {
            (d.1.as_str(), d.2, d.3, d.4, d.5.as_str(), d.6.as_str())
                == (want.file.as_str(), want.line, want.column, want.width, want.message.as_str(), want.label.as_str())
        });
        if !fits || strict.iter().any(|d| d.0 != want.code) {
            failures.push(format!(
                "{name}: got {strict:?}\n  want {} {}:{}:{} width {} {:?} {:?}",
                want.code, want.file, want.line, want.column, want.width, want.message, want.label
            ));
        }
    }
    assert!(checked > 20, "{checked}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_fixed_program_gets_no_strict_diagnostic() {
    let mut failures = Vec::new();
    for name in rejected_names() {
        let (_, fixed) = rejected_paths(&name);
        let strict: Vec<_> =
            diagnostics(&program(&fixed)).into_iter().filter(|d| d.0.starts_with("strict::")).collect();
        if !strict.is_empty() {
            failures.push(format!("{name}: {strict:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_accepted_program_gets_no_strict_diagnostic() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for entry in std::fs::read_dir(suite("accepted")).expect("the accepted folder").flatten() {
        let path = entry.path();
        let is_program = path.is_dir() || path.extension().is_some_and(|e| e == "ts" || e == "tsx");
        if !is_program {
            continue;
        }
        checked += 1;
        let strict: Vec<_> = diagnostics(&program(&path)).into_iter().filter(|d| d.0.starts_with("strict::")).collect();
        if !strict.is_empty() {
            failures.push(format!("{}: {strict:?}", path.display()));
        }
    }
    assert!(checked > 30, "{checked}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// One program per form of a rule the suite's programs do not use: the code and the line and column of a
/// diagnostic it must give; a line of 0 asks for none.
const FORMS: &[(&str, &str, u32, u32)] = &[
    ("export const part = \"abc\".substr(1);\n", "strict::annex-b", 1, 27),
    ("export const part = \"abc\"[\"substr\"](1);\n", "strict::annex-b", 1, 27),
    (
        "declare const s: string | string[];\nexport const f: unknown = typeof s === \"string\" ? s.big() : s;\n",
        "strict::annex-b",
        2,
        53,
    ),
    ("export const r: unknown = /a/.compile(\"b\");\n", "strict::annex-b", 1, 31),
    (
        "const none = (): never => {\n  throw new Error();\n};\nexport const r: RegExp = {\n  compile: none,\n  exec: none,\n  test: none,\n  toString: none,\n  source: \"\",\n  flags: \"\",\n  global: true,\n  ignoreCase: true,\n  multiline: true,\n  sticky: true,\n  unicode: true,\n  dotAll: true,\n  hasIndices: true,\n  unicodeSets: true,\n  lastIndex: 0,\n  [Symbol.match]: none,\n  [Symbol.matchAll]: none,\n  [Symbol.replace]: none,\n  [Symbol.search]: none,\n  [Symbol.split]: none,\n};\n",
        "strict::annex-b",
        5,
        3,
    ),
    ("export const text: unknown = escape(\"a b\");\n", "strict::annex-b", 1, 30),
    ("const a: { valueOf(): unknown } = {};\nexport const b = a.valueOf();\n", "strict::inherited-member", 2, 20),
    (
        "class A {}\nconst a: { toString(): string } = new A();\nexport const b = typeof a.toString;\n",
        "strict::inherited-member",
        3,
        27,
    ),
    ("const a: { toString(): string } = {};\nexport const b = a.toString();\n", "", 0, 0),
    ("const a: { valueOf(): unknown } = { valueOf: () => 1 };\nexport const b = a.valueOf();\n", "", 0, 0),
    ("export function f(a: { valueOf(): unknown }): unknown {\n  return a.valueOf();\n}\n", "", 0, 0),
    ("export const decode: unknown = unescape;\n", "strict::annex-b", 1, 32),
    ("export const year: unknown = new Date().getYear();\n", "strict::annex-b", 1, 41),
    ("const o = { a: 1 };\no.__defineGetter__(\"b\", () => 2);\n", "strict::annex-b", 2, 3),
    (
        "const o = { substr: 1, getYear: 2, compile: 3 };\nexport const all = [o.substr, o.getYear, o.compile, o[\"substr\"]];\n",
        "",
        0,
        0,
    ),
    ("const o = { getYear: 2 };\nexport const year: unknown = o.toGMTString;\n", "", 0, 0),
    (
        "export function escape(text: string): string {\n  return text;\n}\nexport const own = escape(\"a\");\n",
        "",
        0,
        0,
    ),
    ("export const run: unknown = eval;\n", "strict::eval", 1, 29),
    ("export const make: unknown = Function;\n", "strict::function-constructor", 1, 30),
    ("export const wrap: unknown = Proxy;\n", "strict::proxy", 1, 30),
    ("export const own: unknown = Reflect;\n", "strict::proxy", 1, 29),
    ("export const page: unknown = document;\n", "strict::missing-library", 1, 30),
    // JD-137: no memory is of two cores, and the type stays.
    ("export const shared: unknown = new SharedArrayBuffer(8);\n", "strict::missing-library", 1, 36),
    ("export type Bytes = SharedArrayBuffer | ArrayBuffer;\n", "", 0, 0),
    (
        "export function size(box: HTMLCanvasElement): number {\n  return box.width;\n}\n",
        "strict::missing-library",
        1,
        27,
    ),
    (
        "export function open(url: string): unknown {\n  return new WebSocket(url);\n}\n",
        "strict::missing-library",
        2,
        14,
    ),
    ("export const page: unknown = globalThis.document;\n", "strict::missing-library", 1, 41),
    ("export const wrap: unknown = globalThis.Proxy;\n", "strict::proxy", 1, 30),
    ("export const pi: number = globalThis.Math.PI;\n", "", 0, 0),
    (
        "declare const counts: Record<string, number>;\nexport const n: string | undefined = counts[\"a\"];\n",
        "strict::index-signature",
        1,
        23,
    ),
    ("interface HTMLCanvasElement {\n  a: 1;\n}\nexport const box: HTMLCanvasElement = { a: 1 };\n", "", 0, 0),
    ("export const o: unknown = Object.create(null);\n", "strict::prototype", 1, 27),
    ("export const o: unknown = Object.getOwnPropertyNames({ a: 1 });\n", "strict::prototype", 1, 27),
    ("export const o: unknown = Object.fromEntries([[\"a\", 1]]);\n", "strict::index-signature", 1, 27),
    ("export const o: unknown = Object.keys({ a: 1 });\n", "", 0, 0),
    ("const seen = new Set();\nexport { seen };\n", "", 0, 0),
    ("const seen = new WeakSet();\nexport { seen };\n", "", 0, 0),
    ("const seen = new WeakMap();\nexport { seen };\n", "strict::any", 1, 14),
    ("export const held: { a: unknown } = { a: new Map() };\n", "strict::any", 1, 42),
    ("export const names: Map<string, number> = new Map();\n", "", 0, 0),
    ("export const seen = new Set<string>();\n", "", 0, 0),
    ("export const none = new Set([]);\n", "", 0, 0),
    ("const holes = [1, , 3];\nexport { holes };\n", "strict::array-holes", 1, 15),
    // A hole is read as `undefined`, and so are the types of the list.
    ("export const at = [0, , 2].indexOf(undefined);\n", "strict::array-holes", 1, 19),
    ("const n = 3;\nconst slots: number[] = new Array(n);\nexport { slots };\n", "strict::array-holes", 2, 25),
    ("const value: unknown = 1;\nconst n = <number>value;\nexport { n };\n", "strict::unchecked-cast", 2, 11),
    ("const name = \"x\";\nexport const m = import(`./${name}`);\n", "strict::dynamic-import", 2, 18),
    ("export const f = Function(\"return 1\");\n", "strict::function-constructor", 1, 18),
    ("export const a: unknown = Object.assign(Date, { b: 1 });\n", "strict::object-assign", 1, 27),
    ("export const a: unknown = Object.assign({ b: 1 });\n", "strict::object-assign", 1, 27),
    ("const o = { a: 1 };\nexport const v: unknown = Reflect.get(o, \"a\");\n", "strict::proxy", 2, 27),
    // The parameters have the types of a handler, which rt does not have.
    ("export const p: unknown = new Proxy([1], { has: (_, name) => name === \"a\" });\n", "strict::proxy", 1, 27),
    ("export const r: unknown = Proxy.revocable({}, {});\n", "strict::proxy", 1, 27),
    (
        "const point = { x: 1 };\n(<{ x: number; z?: number }>point).z = 2;\nexport { point };\n",
        "strict::add-property",
        2,
        35,
    ),
    ("function Shape(): void {}\nShape.prototype.area = 1;\nexport { Shape };\n", "strict::prototype", 2, 1),
    ("declare const o: { __proto__: object };\nexport const p: unknown = o.__proto__;\n", "strict::prototype", 2, 27),
    (
        "function read(): unknown {\n  return 1;\n}\nexport const n: unknown = read().length;\n",
        "strict::unknown-use",
        4,
        27,
    ),
    ("export const told = Promise.resolve(1).catch((error) => error.message);\n", "strict::any", 1, 57),
    (
        "export const told = Promise.resolve(1).catch((error) => error instanceof Error ? error.message : error);\n",
        "",
        0,
        0,
    ),
    ("export const told = Promise.resolve(1).catch((error: Error) => error.message);\n", "", 0, 0),
    ("const mark = new PerformanceMark(\"a\");\nexport const a: unknown = mark.detail.b.c;\n", "strict::any", 2, 27),
    ("const mark = new PerformanceMark(\"a\");\nexport const a: unknown = mark.detail();\n", "strict::any", 2, 27),
    ("const mark = new PerformanceMark(\"a\");\nexport const a: unknown = 1 + mark.detail;\n", "strict::any", 2, 31),
    ("const mark = new PerformanceMark(\"a\");\nexport const a: unknown = -mark.detail;\n", "strict::any", 2, 28),
    (
        "const mark = new PerformanceMark(\"a\");\nfor (const a of mark.detail) {\n  console.log(a);\n}\n",
        "strict::any",
        2,
        17,
    ),
    ("const mark = new PerformanceMark(\"a\");\nexport const a: number = mark.detail;\n", "", 0, 0),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst lost = Promise.resolve(new Box()).catch((error) => error);\nexport const p: Promise<Box> = lost;\n",
        "strict::any",
        6,
        32,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst lost = Promise.resolve(new Box()).catch((error) => error);\nexport const p = lost as Promise<Box>;\n",
        "strict::any",
        6,
        18,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst lost = Promise.resolve(new Box()).catch((error) => error);\nexport async function read(): Promise<Box> {\n  return lost;\n}\n",
        "strict::any",
        7,
        10,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst held = [mark.detail];\nexport const list: Box[] = held;\n",
        "strict::any",
        6,
        28,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst held = [mark.detail];\nexport const list: Box[] = [...held, new Box()];\n",
        "strict::any",
        6,
        32,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst held = { box: mark.detail };\nexport const whole: { box: Box } = held;\n",
        "strict::any",
        6,
        36,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst held: unknown = mark.detail;\nexport const map: Map<string, Box> | null = held instanceof Map ? held : null;\n",
        "strict::any",
        6,
        45,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst make = () => mark.detail;\nexport const made: () => Box = make;\n",
        "strict::any",
        6,
        32,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const list: Box[] = mark.detail;\n",
        "strict::any",
        5,
        28,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const map: Map<string, number> = mark.detail;\n",
        "strict::any",
        5,
        41,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\ninterface Held {\n  box: Box;\n}\nexport const whole: Held = mark.detail;\n",
        "strict::any",
        8,
        28,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const told = Promise.resolve(1).catch((all: Box[]) => all.length);\n",
        "strict::any",
        5,
        46,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nfunction widest<T extends Box>(box: T): number {\n  return box.width;\n}\nexport const w: number = widest(mark.detail);\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst lost = Promise.resolve(1).catch(async (error) => error);\nexport const p: Promise<number | Box> = lost;\n",
        "strict::any",
        6,
        41,
    ),
    (
        "export function next<T>(given: T | ((before: T) => T), value: T): T {\n  return typeof given === \"function\" ? (given as (before: T) => T)(value) : given;\n}\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nlet count = 1;\ncount += mark.detail;\nexport { count };\n",
        "strict::any",
        6,
        10,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nconst lost = Promise.resolve(new Box()).catch((error) => error);\nexport const p: Promise<unknown> = lost;\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const box: Box = mark.detail;\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const box = mark.detail as Box;\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const told = Promise.resolve(1).catch((box: Box) => box.width);\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const none: Map<string, Box> = new Map();\nexport const list: Box[] = [];\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const names: string[] = mark.detail;\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const at: Date = mark.detail;\nexport const bytes: Uint8Array = mark.detail;\n",
        "",
        0,
        0,
    ),
    (
        "class Box {\n  width = 1;\n}\nconst mark = new PerformanceMark(\"a\");\nexport const whole: { name: string } | undefined = mark.detail;\n",
        "",
        0,
        0,
    ),
    ("export const r: unknown = (0, eval)(\"1\");\n", "strict::eval", 1, 27),
    ("export const r: unknown = globalThis.eval(\"1\");\n", "strict::eval", 1, 27),
    ("function copy(u: unknown): object {\n  return { ...u };\n}\nexport { copy };\n", "strict::object-spread", 2, 12),
    ("export const make = (): unknown => class {};\n", "strict::class-factory", 1, 36),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    count = v;\n  },\n};\n",
        "strict::shared-mutation",
        4,
        5,
    ),
    ("for (var i = 0; i < 1; i++) {}\n", "strict::var", 1, 6),
    ("for (var k in { a: 1 }) {}\n", "strict::var", 1, 6),
    ("for (var v of [1]) {}\n", "strict::var", 1, 6),
    // The official compiler refuses a quoted name here itself (TS1035).
    ("declare const s: symbol;\nmodule \"plugins\" {}\nexport { s };\n", "", 0, 0),
    ("function fail(): never {\n  throw { code: 1 };\n}\nexport { fail };\n", "strict::throw-non-error", 2, 3),
    ("function fail(): never {\n  throw [1];\n}\nexport { fail };\n", "strict::throw-non-error", 2, 3),
    (
        "function fail(e: { message: string }): never {\n  throw e;\n}\nexport { fail };\n",
        "strict::throw-non-error",
        2,
        3,
    ),
    (
        "class P {}\nfunction fail(e: P | Error): never {\n  throw e;\n}\nexport { fail };\n",
        "strict::throw-non-error",
        3,
        3,
    ),
    (
        "class P<T> { x?: T }\nfunction fail(e: P<string>): never {\n  throw e;\n}\nexport { fail };\n",
        "strict::throw-non-error",
        3,
        3,
    ),
    (
        "function fail<T extends string[]>(e: T): never {\n  throw e;\n}\nexport { fail };\n",
        "strict::throw-non-error",
        2,
        3,
    ),
    ("function fail(e: () => void): never {\n  throw e;\n}\nexport { fail };\n", "strict::throw-non-error", 2, 3),
    ("class P {}\nfunction fail(): never {\n  throw P;\n}\nexport { fail };\n", "strict::throw-non-error", 3, 3),
    ("enum E { A }\nfunction fail(e: E): never {\n  throw e;\n}\nexport { fail };\n", "strict::throw-non-error", 3, 3),
    ("function fail(): never {\n  throw 404;\n}\nexport { fail };\n", "strict::throw-non-error", 2, 3),
    ("export const anything: {} = 1;\n", "strict::opaque-type", 1, 24),
    ("export const box: Object = 1;\n", "strict::opaque-type", 1, 19),
    ("interface Row extends Array<string> {\n  a?: 1;\n}\nexport type { Row };\n", "strict::array-property", 1, 11),
    (
        "interface Row extends ReadonlyArray<string> {}\ninterface A extends Row {\n  a(): void;\n}\nexport type { A };\n",
        "strict::array-property",
        2,
        11,
    ),
    (
        "interface A {\n  a: 1;\n}\ninterface Row<T> extends A, Array<T> {}\nexport type { Row };\n",
        "strict::array-property",
        4,
        11,
    ),
    ("export const a = [[1]].concat([2]);\n", "strict::concat-elements", 1, 31),
    ("export const a = { one<T>(of: T): T {\n  return of;\n} };\n", "strict::generic-member", 1, 20),
    ("export const a = { one<T>(of: T): boolean {\n  return of === undefined;\n} };\n", "", 0, 0),
    ("export const a = { one<T>(...of: T[]): number {\n  return of.length;\n} };\n", "strict::generic-member", 1, 20),
    ("export const a = { one: <T>(of: T[]): void => {} };\n", "strict::generic-member", 1, 20),
    ("function one<T>(of: T): T {\n  return of;\n}\nexport const a = [one];\n", "strict::generic-member", 4, 19),
    ("function one<T>(of: T): T {\n  return of;\n}\nexport const a: unknown = one;\n", "", 0, 0),
    (
        "function one<T>(of: T): T {\n  return of;\n}\nfunction b(): void {}\nb.one = one;\nexport const a = b.one(1);\n",
        "",
        0,
        0,
    ),
    ("function one<T>(of: T): boolean {\n  return of === 1;\n}\nexport const a = one;\n", "", 0, 0),
    (
        "type One<A> = <T>(of: T) => T | A;\nfunction same<T>(of: T): T {\n  return of;\n}\n\
         export const a: { one: One<string> } = { one: same };\n",
        "strict::generic-member",
        5,
        42,
    ),
    (
        "interface One {\n  one<T>(of: T): T;\n}\nexport function f(of: One): One {\n  return { ...of };\n}\n",
        "strict::generic-member",
        5,
        15,
    ),
    ("export const a = [[1]].concat([[2]], [3]);\n", "strict::concat-elements", 1, 38),
    (
        "class A {\n  m(): string {\n    return \"a\";\n  }\n}\nexport const a = new A();\na.m = () => \"b\";\n",
        "strict::method-write",
        7,
        1,
    ),
    (
        "class A {\n  m(): string {\n    return \"a\";\n  }\n}\nexport class B extends A {\n  override m = (): string => \"b\";\n}\n",
        "strict::method-write",
        7,
        12,
    ),
    (
        "export abstract class A {\n  abstract m(): string;\n}\nexport class B extends A {\n  m = (): string => \"b\";\n}\n",
        "strict::method-write",
        5,
        3,
    ),
    (
        "export class A {\n  m?(): string;\n}\nexport class B extends A {\n  override m = (): string => \"b\";\n}\n",
        "",
        0,
        0,
    ),
    (
        "export class A {\n  static m(): string {\n    return \"a\";\n  }\n}\nA.m = () => \"b\";\n",
        "strict::method-write",
        6,
        1,
    ),
    ("export class A {\n  m = (): string => \"a\";\n}\nexport const a = new A();\na.m = () => \"b\";\n", "", 0, 0),
    ("interface M {\n  m(): string;\n}\nexport const a: M = { m: () => \"a\" };\na.m = () => \"b\";\n", "", 0, 0),
    ("export const a = new Date(5);\na.getTime = () => 7;\n", "strict::method-write", 2, 1),
    ("export const a = [1];\na.push = () => 7;\n", "strict::method-write", 2, 1),
    ("export const a = Promise.resolve(1);\na.catch = () => Promise.resolve(2);\n", "strict::method-write", 2, 1),
    ("export const a = new AbortController().signal;\na.onabort = () => {};\n", "", 0, 0),
    ("export const a = [[1]].concat(...[[2]]);\n", "strict::concat-elements", 1, 35),
    ("const more = [[2]];\nexport const a = [[1]].concat(...more);\n", "strict::concat-elements", 2, 34),
    ("export function f<T>(all: T[], one: T): T[] {\n  return all.concat(one);\n}\n", "strict::concat-elements", 2, 21),
    (
        "export function f<T extends object | string>(all: T[], one: T): T[] {\n  return all.concat(one);\n}\n",
        "strict::concat-elements",
        2,
        21,
    ),
    (
        "export function f(all: (string | number[])[], one: string | number[]): unknown {\n  return all.concat(one);\n}\n",
        "strict::concat-elements",
        2,
        21,
    ),
    ("export const a = [[1]].concat([[2]], []);\nexport const b = [1].concat([2], 3);\n", "", 0, 0),
    ("export function f<T extends string>(all: T[], one: T): T[] {\n  return all.concat(one, all);\n}\n", "", 0, 0),
    ("export const a = [1, \"a\"].concat([2], \"b\");\nexport const b = \"a\".concat(\"b\");\n", "", 0, 0),
    ("export function f(all: unknown[], one: unknown): unknown[] {\n  return all.concat(one, [1]);\n}\n", "", 0, 0),
    ("const p: [number, number] = [1, 2];\np.push(1);\nexport { p };\n", "strict::tuple-size", 2, 3),
    ("const p: [number, number] = [1, 2];\np.pop();\nexport { p };\n", "strict::tuple-size", 2, 3),
    ("const p: [number, number] = [1, 2];\np.shift();\nexport { p };\n", "strict::tuple-size", 2, 3),
    ("const p: [number, number] = [1, 2];\np.unshift(1);\nexport { p };\n", "strict::tuple-size", 2, 3),
    ("const p: [number, number] = [1, 2];\np.splice(0, 1);\nexport { p };\n", "strict::tuple-size", 2, 3),
    (
        "export function f(p: [number, number] | undefined, i: number): void {\n  p?.push(i);\n}\n",
        "strict::tuple-size",
        2,
        6,
    ),
    (
        "export function f(p: [number, number] | number[], i: number): void {\n  p.push(i);\n}\n",
        "strict::tuple-size",
        2,
        5,
    ),
    (
        "export function f(p: { at: [number, number] }, i: number): void {\n  p.at.push(i);\n}\n",
        "strict::tuple-size",
        2,
        8,
    ),
    ("export function f(p: [number, number], i: number): void {\n  p[\"push\"](i);\n}\n", "strict::tuple-size", 2, 5),
    (
        "export function f(p: [number, number] & { a?: number }, i: number): void {\n  p.push(i);\n}\n",
        "strict::tuple-size",
        2,
        5,
    ),
    ("export function f<T extends [number, number]>(p: T): void {\n  p.push(1);\n}\n", "strict::tuple-size", 2, 5),
    ("const p: [number, number] = [1, 2];\nexport const add = p.push;\n", "strict::tuple-size", 2, 22),
    ("export function f(p: [number, number], i: number): void {\n  p[i] = 1;\n}\n", "strict::tuple-size", 2, 3),
    (
        "export function f(p: [number, number] | number[], i: number): void {\n  p[i] = 1;\n}\n",
        "strict::tuple-size",
        2,
        3,
    ),
    ("export function f(p: [number, number], i: number): void {\n  [p[i]] = [1];\n}\n", "strict::tuple-size", 2, 4),
    ("export function f(p: [number, number], i: number): void {\n  p[i]!++;\n}\n", "strict::tuple-size", 2, 3),
    ("export function f(p: [number, number], i: number): void {\n  (p[i]) = 1;\n}\n", "strict::tuple-size", 2, 4),
    (
        "export function f(p: [number, number], i: number): void {\n  for (p[i] of [1]) {\n  }\n}\n",
        "strict::tuple-size",
        2,
        8,
    ),
    ("const p: [number, number] = [1, 2];\np.length = 2;\nexport { p };\n", "strict::tuple-size", 2, 1),
    (
        "export function f(p: [number, number], i: number): void {\n  p.sort();\n  p.fill(i);\n  p[0] = i;\n}\n",
        "",
        0,
        0,
    ),
    ("export function f(p: [number, number], i: 0 | 1): void {\n  p[i] = 1;\n}\n", "", 0, 0),
    ("export function f(p: [number, number?], i: number): void {\n  p.push(i);\n  p[i] = 1;\n}\n", "", 0, 0),
    ("export function f(p: [number, ...number[]], i: number): void {\n  p.push(i);\n  p[i] = 1;\n}\n", "", 0, 0),
    ("export function f(p: number[], i: number): void {\n  p.push(i);\n  p[i] = 1;\n}\n", "", 0, 0),
    ("const p: [number, number] = [1, 2];\nexport const a: number[] = p;\n", "strict::tuple-as-array", 2, 28),
    (
        "const p: [number, number] = [1, 2];\ndeclare function f(a: number[]): void;\nf(p);\nexport { p };\n",
        "strict::tuple-as-array",
        3,
        3,
    ),
    (
        "const p: [number, number] = [1, 2];\ndeclare function f<T>(a: T[]): void;\nf(p);\nexport { p };\n",
        "strict::tuple-as-array",
        3,
        3,
    ),
    ("const p: [number, number] = [1, 2];\nexport const a = p as number[];\n", "strict::tuple-as-array", 2, 18),
    ("const p: [number, number] = [1, 2];\nexport const a: string | number[] = p;\n", "strict::tuple-as-array", 2, 37),
    (
        "const p: [number, number] = [1, 2];\nexport const a: { b: number[] } = { b: p };\n",
        "strict::tuple-as-array",
        2,
        40,
    ),
    ("export const f = (p: { b: [number, number] }): { b: number[] } => p;\n", "strict::tuple-as-array", 1, 67),
    ("export const f = (p: [number, number][]): number[][] => p;\n", "strict::tuple-as-array", 1, 57),
    ("export const f = <T extends [number, number]>(p: T): number[] => p;\n", "strict::tuple-as-array", 1, 66),
    (
        "declare function g(a: number[]): void;\nexport const f: (p: [number, number]) => void = g;\n",
        "strict::tuple-as-array",
        2,
        49,
    ),
    (
        "export function f(p: [number, number] | null): number[] {\n  return p ?? [];\n}\n",
        "strict::tuple-as-array",
        2,
        10,
    ),
    (
        "const p: [number, number] = [1, 2];\nexport const a: readonly number[] = p;\nexport const b: number[] = [...p];\n",
        "",
        0,
        0,
    ),
    ("const p: [number, number] = [1, 2];\nexport const a: [number, number] | number[] = p;\n", "", 0, 0),
    (
        "const p: [number, number] = [1, 2];\ndeclare function f(...all: number[]): void;\nf(1, 2);\nf(...p);\n",
        "",
        0,
        0,
    ),
    ("export const a: number[] | string[] | [boolean, string] = [1, 2];\n", "", 0, 0),
    ("export const a: { b: number[] | [boolean, string] } = { b: [1, 2] };\n", "", 0, 0),
    (
        "export const f = (p: [number, number]): number[][] | [[boolean, string]] => [p, [1]];\n",
        "strict::tuple-as-array",
        1,
        77,
    ),
    ("export function f(p: [number, number], a: number[]): void {\n  [...a] = p;\n}\n", "", 0, 0),
    (
        "const all = (...values: number[]): number => values.length;\nexport const f: (...of: [number, number]) => number = all;\n",
        "",
        0,
        0,
    ),
    ("export const f = (p: [number, number?], q: [number, ...number[]]): number[][] => [p, q];\n", "", 0, 0),
    ("export const f = (all: number[][]): number[][] => [[1, 2], []].concat(all);\n", "", 0, 0),
    ("export const f = (s?: string): string | undefined => s?.substr(1);\n", "strict::annex-b", 1, 57),
    ("export default interface Row extends Array<string> {\n  a: 1;\n}\n", "strict::array-property", 1, 26),
    ("interface Row<T> extends Array<T> {}\nexport type { Row };\n", "", 0, 0),
    ("export const map: { [k: string]: number } = {};\n", "strict::index-signature", 1, 21),
    ("export interface Table {\n  [k: string]: number;\n}\n", "strict::index-signature", 2, 3),
    ("type K = string;\nexport const map: Record<K, number> = {};\n", "strict::index-signature", 2, 19),
    ("export const map: Record<`a${string}`, number> = {};\n", "strict::index-signature", 1, 19),
    ("export const map: { [K in string]: number } = {};\n", "strict::index-signature", 1, 19),
    ("export const map: { [K in \"a\"]: number } = { a: 1 };\n", "", 0, 0),
    ("export const map = { a: 1 } satisfies { [K in string]: number };\n", "", 0, 0),
    ("export class Table {\n  readonly [k: string]: number;\n}\n", "strict::index-signature", 2, 3),
    ("import fs = require(\"fs\");\nexport { fs };\n", "strict::require", 1, 1),
    ("const value = 1;\nexport = value;\n", "strict::require", 2, 1),
    (
        "class Holder {\n  static make = function () {\n    return this;\n  };\n}\nexport { Holder };\n",
        "strict::free-this",
        3,
        12,
    ),
    ("export const t: unknown = this;\n", "strict::free-this", 1, 27),
    ("export const o = {\n  n: 1,\n  f(): number {\n    return this.n;\n  },\n};\n", "strict::free-this", 4, 12),
    (
        "export const o = {\n  n: 1,\n  f: function (): number {\n    return this.n;\n  },\n};\n",
        "strict::free-this",
        4,
        12,
    ),
    (
        "export const o = {\n  n: 1,\n  f(): number {\n    return ((): number => this.n)();\n  },\n};\n",
        "strict::free-this",
        4,
        27,
    ),
    ("export const o = {\n  n: 1,\n  f(k = this.n): number {\n    return k;\n  },\n};\n", "strict::free-this", 3, 9),
    (
        "export class A {\n  f(): object {\n    return { n: 1, g(): unknown { return this; } };\n  }\n}\n",
        "strict::free-this",
        3,
        42,
    ),
    ("export const o = {\n  n: 1,\n  get f(): number {\n    return this.n;\n  },\n};\n", "", 0, 0),
    ("export const o = {\n  n: 1,\n  f(this: { n: number }): number {\n    return this.n;\n  },\n};\n", "", 0, 0),
    (
        "interface S {\n  n: number;\n  f(this: S): number;\n}\nexport const o: S = {\n  n: 1,\n  f() {\n    return this.n;\n  },\n};\n",
        "",
        0,
        0,
    ),
    (
        "function size(): number {\n  const n: typeof this.n = 1;\n  return n;\n}\nexport { size };\n",
        "strict::free-this",
        2,
        19,
    ),
    (
        "const k = \"a\";\nfunction get(): unknown {\n  return this[k];\n}\nexport { get };\n",
        "strict::free-this",
        3,
        10,
    ),
    ("const n = 1;\nexport const same = n == void 0 ? 1 : 2;\n", "strict::loose-equality", 0, 0),
    ("declare const v: string | null;\nexport const empty = v == null;\n", "", 0, 0),
    ("export const top: unknown = arguments;\n", "", 0, 0),
    ("export const loaded: unknown = import(\"./main\");\n", "", 0, 0),
    ("export const text = String();\n", "", 0, 0),
    ("export const shared: unknown = Symbol.for(\"k\");\n", "strict::symbol", 1, 32),
    ("export const own: unique symbol = Symbol();\n", "", 0, 0),
    ("const extra = { b: 2 };\nexport const merged: unknown = Object.assign({ a: 1 }, extra);\n", "", 0, 0),
    (
        "declare const sizes: number[];\nexport const spread: number[] = new Array(...sizes);\n",
        "strict::array-holes",
        2,
        33,
    ),
    ("export const pairs: number[] = new Array(1, 2);\n", "", 0, 0),
    ("export const named: string[] = new Array(\"a\");\n", "", 0, 0),
    ("declare const o: { __proto__: object | null };\no.__proto__ = null;\n", "strict::prototype", 2, 1),
    ("declare const o: { a: { b: number } };\no.a.b = 1;\nexport { o };\n", "", 0, 0),
    ("declare const o: { a: number };\n(<{ a: number }>o).a = 2;\nexport { o };\n", "", 0, 0),
    ("declare const n: number;\n(<number>n).toFixed = n.toFixed;\nexport { n };\n", "strict::detached-method", 2, 23),
    ("export const f: unknown = [1].slice;\n", "strict::detached-method", 1, 27),
    ("export const f: unknown = Promise.resolve;\n", "strict::detached-method", 1, 27),
    ("function C(): void {}\nexport const p: unknown = Promise.all.call(C, []);\n", "strict::detached-method", 2, 27),
    ("export const p = Promise.all([]).then(() => typeof Promise.race);\n", "", 0, 0),
    ("export const f: unknown = Uint8Array.from;\n", "strict::detached-method", 1, 27),
    ("export const b = [Uint8Array.of(1), Uint8Array.from([1])];\n", "", 0, 0),
    ("function C(): void {}\nexport const a: unknown = Array.of.call(C, 1);\n", "strict::detached-method", 2, 27),
    ("export const f = Array.of;\n", "strict::generic-member", 1, 18),
    ("export const f = Object.freeze;\n", "strict::generic-member", 1, 18),
    ("export const f = typeof Object.freeze;\n", "", 0, 0),
    ("export const n = Math.max.apply(null, [1, 2]);\n", "", 0, 0),
    ("export const f: unknown = Iterator.from.call(null, [1].values());\n", "strict::generic-member", 1, 27),
    (
        "const name = (n: number): string => `a${n}`;\nexport const o: unknown = { [name(1)]: 1 };\n",
        "strict::dynamic-key",
        2,
        29,
    ),
    (
        "const name = (n: number): string => `a${n}`;\nexport const o: unknown = { [name(1)](): number { return 1; } };\n",
        "strict::dynamic-key",
        2,
        29,
    ),
    (
        "const form = { a: 1, b: 2 };\nexport const put = (k: \"a\" | \"b\"): unknown => ({ ...form, [k]: 3 });\n",
        "strict::dynamic-key",
        2,
        59,
    ),
    ("export const one = <K extends string>(k: K): unknown => ({ [k]: 1 });\n", "strict::dynamic-key", 1, 60),
    (
        "const k = \"a\";\nconst n = 3;\nenum E { A = \"x\" }\nexport const o = { [k]: 1, [n]: 2, [E.A]: 3, [`t`]: 4, [\"u\" + \"v\"]: 5 };\n",
        "strict::dynamic-key",
        4,
        56,
    ),
    (
        "const mark: unique symbol = Symbol(\"m\");\nconst k = \"a\";\nexport const o: unknown = { [mark]: 1, [k]: 2, *[Symbol.iterator]() {} };\n",
        "",
        0,
        0,
    ),
    ("export const copy = { ...new Map<string, number>() };\n", "strict::object-spread", 1, 23),
    (
        "const d = Math.random() > 2 ? new Date() : undefined;\nexport const copy: unknown = Object.assign({}, d);\n",
        "strict::object-spread",
        2,
        48,
    ),
    (
        "export function f<T extends object>(v: T): object {\n  return Object.assign({ a: 1 }, v);\n}\n",
        "strict::object-spread",
        2,
        34,
    ),
    ("export const copy = { ...new Error(\"no\") };\n", "", 0, 0),
    (
        "class Bag {\n  has<S>(value: S): boolean {\n    return value === 1;\n  }\n}\nexport const held = new Bag().has;\n",
        "strict::generic-member",
        6,
        21,
    ),
    ("function show<T>(v: T): string {\n  return String(v);\n}\nexport const held = show;\n", "", 0, 0),
    ("Promise.resolve = () => { throw new Error(\"no\"); };\nexport {};\n", "strict::method-write", 1, 1),
    ("Math.max = () => 1;\nexport {};\n", "strict::method-write", 1, 1),
    ("export const n: unknown = [1].slice.call([2], 0);\n", "strict::detached-method", 1, 27),
    ("export const n: unknown = \"a\"[\"at\"].bind(\"a\");\n", "strict::detached-method", 1, 27),
    ("declare const p: Promise<number>;\nexport const { then } = p;\n", "strict::detached-method", 2, 16),
    (
        "declare const p: Promise<number> | undefined;\nexport const t: unknown = p?.then;\n",
        "strict::detached-method",
        2,
        27,
    ),
    ("declare const f: () => void;\nexport const t: unknown = f.call;\n", "strict::detached-method", 2, 27),
    (
        "declare const m: Map<string, number>;\nexport const t: unknown = m.get.bind(m);\n",
        "strict::detached-method",
        2,
        27,
    ),
    ("declare const p: Promise<number>;\nexport const t = typeof p.then;\n", "", 0, 0),
    ("declare const p: Promise<number> | undefined;\nexport const t = p?.then((n) => n);\n", "", 0, 0),
    ("class A {\n  get(): number {\n    return 1;\n  }\n}\nexport const get = new A().get;\n", "", 0, 0),
    ("const o = { slice: (): number => 1 };\nexport const { slice } = o;\n", "", 0, 0),
    ("export const { length } = [1];\n", "", 0, 0),
    ("declare const u: Uint8Array;\nexport const s = u.slice.call(u, 1);\n", "", 0, 0),
    ("export const f = [1][\"slice\"];\n", "strict::detached-method", 1, 18),
    ("export const f = [1][\"slice\"](1).length;\n", "", 0, 0),
    ("class A {}\nexport const p = A[\"prototype\"];\n", "strict::prototype", 2, 18),
    ("export const f = (g: () => void): number => g[\"length\"];\n", "strict::function-constant", 1, 45),
    ("export const g: unknown = globalThis;\n", "strict::global-object", 1, 27),
    ("const key = \"File\";\nexport const t: unknown = key in globalThis;\n", "strict::global-object", 2, 34),
    ("export const t: unknown = globalThis?.Math;\n", "strict::global-object", 1, 27),
    ("export const t = typeof globalThis;\nexport const m = globalThis.Math.max(1, 2);\n", "", 0, 0),
    ("export const t = \"File\" in globalThis;\n", "", 0, 0),
    (
        "class A {\n  static n = 1;\n}\nclass B extends A {}\nexport const f = (c: typeof A): number => c.n;\n",
        "strict::class-value",
        5,
        43,
    ),
    (
        "class A {\n  static n = 1;\n}\nclass B extends A {}\nexport const f = ({ n }: typeof A): number => n;\n",
        "strict::class-value",
        5,
        21,
    ),
    (
        "class A {\n  static n = 1;\n}\nclass B extends A {}\nconst c: typeof A = B;\nexport const { n } = c;\n",
        "strict::class-value",
        6,
        16,
    ),
    (
        "class A {\n  static n = 1;\n}\nclass B extends A {}\nexport function f(c: typeof A): void {\n  c.n = 2;\n}\n",
        "strict::class-value",
        6,
        3,
    ),
    (
        "class A {\n  static n = 1;\n}\nclass B extends A {}\nlet n = 0;\nexport const f = (c: typeof A): void => {\n  ({ n } = c);\n};\nexport { n };\n",
        "strict::class-value",
        7,
        6,
    ),
    ("class A {\n  static n = 1;\n}\nclass B extends A {}\nexport const { n } = A;\nexport const m = B.n;\n", "", 0, 0),
    (
        "class A {\n  static n = 1;\n  static of(): number {\n    return this.n;\n  }\n}\nconst of = (): typeof A => A;\nexport const n = of().n;\n",
        "strict::class-value",
        8,
        18,
    ),
    (
        "class A {\n  static n = 1;\n  static of(): number {\n    return this.n;\n  }\n}\nconst c = A;\nexport const n = c.n + c.of();\nexport const f = ({ n }: typeof A): number => n;\n",
        "",
        0,
        0,
    ),
    (
        "class A {\n  static n = 1;\n}\nclass B extends A {}\nexport const f = <T extends typeof A>(c: T): number => c.n;\n",
        "strict::class-value",
        5,
        56,
    ),
    (
        "class A {\n  static n = 1;\n}\nexport const f = (c: typeof A | null): number => c?.n ?? 0;\n",
        "strict::class-value",
        4,
        50,
    ),
    (
        "class A {\n  static n = 1;\n}\nclass C {\n  static n = 2;\n}\nexport const f = (c: typeof A | typeof C): number => c.n;\n",
        "strict::class-value",
        7,
        54,
    ),
    (
        "class A {\n  static n = 1;\n}\nexport class Held<T extends typeof A> {\n  constructor(readonly of: T) {}\n  n(): number {\n    return this.of.n;\n  }\n}\n",
        "strict::class-value",
        7,
        12,
    ),
    (
        "class A {\n  static n = 1;\n}\nexport const f = <T extends typeof A, K extends T>(c: T | null, k: K): number => c === null ? k.n : c.n;\n",
        "",
        0,
        0,
    ),
    (
        "class A {\n  static n = 1;\n}\nexport const f = <T extends typeof A>(c: T): number => {\n  const { n, ...rest } = c;\n  void rest;\n  return n;\n};\n",
        "strict::object-spread",
        5,
        14,
    ),
    ("class Base {\n  static sides = 2;\n}\nexport const o: { sides: number } = Base;\n", "strict::class-value", 4, 37),
    (
        "class Base {\n  static sides = 2;\n}\nexport const o: { sides?: number } | null = Base;\n",
        "strict::class-value",
        4,
        45,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nexport const o = Base as { sides: number };\n",
        "strict::class-value",
        4,
        18,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nconst held = { of: Base };\nexport const o: { of: { sides: number } } = held;\n",
        "strict::class-value",
        5,
        45,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nexport const o: { of: { sides: number } } = { of: Base };\n",
        "strict::class-value",
        4,
        51,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nexport const o: { sides: number }[] = [Base];\n",
        "strict::class-value",
        4,
        40,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nconst f = (s: { sides: number }): number => s.sides;\nexport const n = f(Base);\n",
        "strict::class-value",
        5,
        20,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nexport const f = (): { sides: number } => Base;\n",
        "strict::class-value",
        4,
        43,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nconst f = <T extends { sides: number }>(s: T): number => s.sides;\nexport const n = f(Base);\n",
        "strict::class-value",
        5,
        20,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nconst f = <T extends { sides: number }>(s: T): number => s.sides;\nexport const n = f<typeof Base>(Base);\n",
        "strict::class-value",
        5,
        20,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nconst f = <T extends typeof Base>(s: T): { sides: number } => s;\nexport const n = f(Base);\n",
        "strict::class-value",
        4,
        63,
    ),
    ("const f = (): void => {};\nexport const o: { length: number } = f;\n", "strict::function-constant", 2, 38),
    (
        "const f = <T extends { length: number }>(s: T): number => s.length;\nexport const n = f((): void => {});\n",
        "strict::function-constant",
        2,
        20,
    ),
    (
        "class Base {\n  static sides = 2;\n}\nexport const o: object = Base;\nexport const u: unknown = Base;\nexport const m: new () => Base = Base;\n",
        "",
        0,
        0,
    ),
    ("type Listener = (() => void) | { handle: () => void };\nexport const f: Listener = (): void => {};\n", "", 0, 0),
    (
        "interface I {\n  x: { a: string };\n}\nexport const c: I = class {\n  static x = { a: \"a\" };\n};\n",
        "strict::class-value",
        4,
        21,
    ),
    (
        "interface I {\n  x: { a: string };\n}\nexport const { c = class { static x = { a: \"a\" } } }: { c?: I } = {};\n",
        "strict::class-value",
        4,
        20,
    ),
    (
        "function read<T>(source = class { static held: T }): T {\n  throw new TypeError(typeof source);\n}\nexport const n: string = read(class { static held = \"hello\" });\n",
        "strict::class-value",
        4,
        31,
    ),
    ("const A = class {\n  static n = 1;\n};\nclass B extends A {}\nexport const n = A.n + B.n;\n", "", 0, 0),
    (
        "export function f(): number {\n  class A {\n    static n = 1;\n  }\n  const c = A;\n  return A.n + c.n;\n}\n",
        "strict::class-value",
        6,
        16,
    ),
    (
        "class A {\n  static n = 1;\n}\nclass B extends A {}\nexport const c = { ...A };\n",
        "strict::object-spread",
        5,
        20,
    ),
    (
        "class A {\n  static n = 1;\n  static of(): number {\n    return this.n;\n  }\n}\nexport const { of, ...rest } = A;\n",
        "strict::object-spread",
        7,
        20,
    ),
    (
        "class A {\n  static n = 1;\n  static of(): number {\n    return this.n;\n  }\n}\nlet rest = {};\n({ ...rest } = A);\nexport { rest };\n",
        "strict::object-spread",
        8,
        4,
    ),
    ("class A {}\nexport const p: unknown = A.prototype;\n", "strict::prototype", 2, 27),
    ("export const p: unknown = Map.prototype;\n", "strict::prototype", 1, 27),
    ("export const t = Intl.DateTimeFormat.prototype.format(0);\n", "strict::prototype", 1, 18),
    ("export const o = { prototype: 1 };\nexport const p = o.prototype;\n", "", 0, 0),
    ("export const t = Object.prototype.toString.call(1);\n", "", 0, 0),
    ("class A {}\nexport const c: unknown = new A().constructor;\n", "strict::prototype", 2, 27),
    ("class A {}\nexport const c = new A().constructor === A;\n", "", 0, 0),
    ("export const c = [1].constructor === Array;\n", "strict::prototype", 1, 18),
    ("export const o = { constructor: 1 };\nexport const c = o.constructor;\n", "", 0, 0),
    ("export function f(g: () => void): string {\n  return g.name;\n}\n", "strict::function-constant", 2, 10),
    (
        "const a = (x: number): number => x;\nconst b = (): number => 1;\nconst f = Math.random() > 0.5 ? a : b;\nexport const n = f.length;\n",
        "strict::function-constant",
        4,
        18,
    ),
    (
        "let g = (a: number): number => a;\ng = (): number => 1;\nexport const n = g.length;\n",
        "strict::function-constant",
        3,
        18,
    ),
    (
        "class P {\n  f(a: number, b: number): number {\n    return a + b;\n  }\n}\nclass Q extends P {\n  override f(a: number): number {\n    return a;\n  }\n}\nexport const n = (p: P): number => p.f.length;\nexport { Q };\n",
        "strict::function-constant",
        11,
        36,
    ),
    ("const g = (a: number): number => a;\nconst h = g;\nexport const n = h.length;\n", "", 0, 0),
    ("class A {\n  static size = 1;\n}\nexport const n = A.name;\n", "", 0, 0),
    ("declare function f(s: string): number;\nexport const r = (0, f)(\"x\");\n", "", 0, 0),
    (
        "const counts = { n: 0 };\nexport function bump(): number {\n  counts.n++;\n  let i = 0;\n  i++;\n  return i;\n}\n",
        "",
        0,
        0,
    ),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    [count] = [v];\n  },\n};\n",
        "strict::shared-mutation",
        4,
        6,
    ),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    ({ count } = { count: v });\n  },\n};\n",
        "strict::shared-mutation",
        4,
        8,
    ),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    ({ n: count } = { n: v });\n  },\n};\n",
        "strict::shared-mutation",
        4,
        11,
    ),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    (count) = v;\n  },\n};\n",
        "strict::shared-mutation",
        4,
        5,
    ),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    for (count of [v]) {}\n  },\n};\n",
        "strict::shared-mutation",
        4,
        10,
    ),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    const [count] = [v];\n  },\n};\nexport { count };\n",
        "",
        0,
        0,
    ),
    (
        "class Door {\n  close(): void {}\n}\nconst door = new Door();\nconst other = (): void => {};\n(door.close) = other;\nexport { door };\n",
        "strict::method-write",
        6,
        2,
    ),
    (
        "class Door {\n  close(): void {}\n}\nconst door = new Door();\nconst other = (): void => {};\n[door.close] = [other];\nexport { door };\n",
        "strict::method-write",
        6,
        2,
    ),
    (
        "class Door {\n  close(): void {}\n}\nconst door = new Door();\nconst other = (): void => {};\n({ close: door.close = other } = { close: other });\nexport { door };\n",
        "strict::method-write",
        6,
        11,
    ),
    (
        "class Door {\n  close(): void {}\n}\nconst door = new Door();\nconst other = (): void => {};\nfor (door.close of [other]) {}\nexport { door };\n",
        "strict::method-write",
        6,
        6,
    ),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    count++;\n  },\n};\n",
        "strict::shared-mutation",
        4,
        5,
    ),
    (
        "class Named {\n  toString(): string {\n    return \"n\";\n  }\n}\nexport const text = String(new Named());\n",
        "",
        0,
        0,
    ),
    (
        "class Tagged {\n  readonly [Symbol.toStringTag] = \"t\";\n}\nexport const text = String(new Tagged());\n",
        "",
        0,
        0,
    ),
    ("class Plain {\n  a = 1;\n}\nexport const text = String(new Plain());\n", "strict::object-coercion", 4, 28),
    ("declare const fn: () => number;\nexport const product = fn * 2;\n", "", 0, 0),
    ("declare const point: { x: number };\nexport const product = point * 2;\n", "", 0, 0),
    ("declare const u: unknown;\nexport const has = \"k\" in u ? u : u;\n", "strict::unknown-use", 2, 27),
    ("declare const n: number;\nexport const has = \"k\" in n ? n : n;\n", "", 0, 0),
    ("declare const v: string | null;\nexport const empty = null == v;\n", "", 0, 0),
    ("export function f(arguments: number): number {\n  return arguments;\n}\n", "", 0, 0),
    (
        "let count = 0;\nexport const SHARED = {\n  set value(v: number) {\n    const box = { n: 0 };\n    box.n++;\n    let local = 0;\n    local++;\n    local = v;\n    box.n = v;\n  },\n};\nexport { count };\n",
        "",
        0,
        0,
    ),
    ("declare const v: unknown;\nexport const c = <Missing>v;\n", "", 0, 0),
    ("export function f<T>(x: T): T {\n  return f<T>(x);\n}\n", "", 0, 0),
    ("declare const c: \"a\" | \"b\";\nexport const same = c == \"a\" ? c : c;\n", "strict::loose-equality", 2, 21),
    ("let k: string;\nfor (k in { a: 1 }) {\n}\nexport { k };\n", "strict::for-in", 2, 1),
    ("declare const v: number[] | string;\nexport const empty = Array.isArray() ? v : v;\n", "", 0, 0),
    ("declare const v: number[] | string;\nexport const two = Array.isArray(v, v) ? v : v;\n", "", 0, 0),
    ("declare const v: number[] | string;\nexport const from = Array.from(v) ? v : v;\n", "", 0, 0),
    (
        "export function f(Array: { isArray(x: unknown): boolean }, v: number[] | string): number[] | string {\n  return Array.isArray(v) ? v : v;\n}\n",
        "",
        0,
        0,
    ),
    ("export const a = new Array<number>(3).fill(0);\n", "", 0, 0),
    ("export const a = new Array<number>(3).fill(0, 1);\n", "strict::array-holes", 1, 18),
    ("export const a = Array<number>(3);\n", "strict::array-holes", 1, 18),
    (
        "declare const v: number | string;\nexport const a = new Array<number | string>(v);\n",
        "strict::array-holes",
        2,
        18,
    ),
    ("declare const v: number[];\nexport const a = new Array<number>(...v);\n", "strict::array-holes", 2, 18),
    ("declare const v: [number, number];\nexport const a = new Array<number>(...v);\n", "", 0, 0),
    ("declare const v: string[];\nexport const a = new Array<string>(...v);\n", "", 0, 0),
    ("export function f<T>(v: T): T[] {\n  return new Array<T>(v);\n}\n", "strict::array-holes", 2, 10),
    ("export function f<T extends string>(v: T): T[] {\n  return new Array<T>(v);\n}\n", "", 0, 0),
    ("enum Size { Small = 1 }\nexport const a = new Array<Size>(Size.Small);\n", "strict::array-holes", 2, 18),
    ("declare module \"ext\" {\n  export const v: number;\n}\nexport {};\n", "", 0, 0),
    ("declare const s: unique symbol;\nexport { s };\n", "", 0, 0),
    ("type R = Record;\nexport type { R };\n", "", 0, 0),
    ("export type R = Record<\"a\", number>;\n", "", 0, 0),
    (
        "function withStatic<T extends new (...args: never[]) => object>(target: T, _context: ClassDecoratorContext<T>) {\n  return class extends target {\n    static count = 1;\n  };\n}\nfunction other(_target: unknown, _context: ClassDecoratorContext): void {}\n@other\n@withStatic\nclass User {\n  name = \"ada\";\n}\nexport { User };\n",
        "",
        0,
        0,
    ),
];

#[test]
fn each_form_of_a_rule_reports_where_its_construct_is() {
    let mut failures = Vec::new();
    for (source, code, line, column) in FORMS {
        let got = diagnostics(&[("main.ts".to_owned(), (*source).to_owned())]);
        let strict: Vec<_> = got.iter().filter(|d| d.0.starts_with("strict::")).collect();
        let fits = if *line == 0 {
            strict.is_empty()
        } else {
            strict.iter().any(|d| d.0 == *code && d.2 == *line && d.3 == *column)
        };
        if !fits {
            failures.push(format!("{source:?}: want {code} {line}:{column}, got {got:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_stream_of_a_body_has_bytes() {
    let codes = |made: &str| {
        let text = format!("const stream = {made};\nexport const answer = new Response(stream);\n");
        diagnostics(&[("main.ts".to_owned(), text)]).into_iter().map(|d| d.0).collect::<Vec<_>>()
    };
    assert_eq!(codes("new ReadableStream<Uint8Array>()"), Vec::<String>::new());
    assert_eq!(codes("new ReadableStream()"), ["strict::any"]);
    let texts = codes("new ReadableStream<string>()");
    assert!(!texts.is_empty() && !texts.contains(&"strict::any".to_owned()), "{texts:?}");
}

#[test]
fn the_typed_arrays_of_std_may_have_elements() {
    let text = rtc_types::text_of("rt:lang/typed_array.ts");
    let signatures = |text: &str| {
        let found = diagnostics(&[("../lang/typed_array.ts".to_owned(), text.to_owned())]);
        found.iter().filter(|d| d.0 == "strict::index-signature").count()
    };
    assert_eq!(signatures(text), 0);
    // Alone, the module does not have its base, so its `override` are errors, and a part with one has no strict rules.
    let other = text.replace("override ", "");
    assert_eq!(signatures(&other), 1);
}

#[test]
fn a_module_is_no_value() {
    let of = |text: &str| {
        let shapes = "export const area = 3;\nexport type Size = number;\nexport function draw(): void {}\n";
        let files = [
            ("main.ts", format!("import * as shapes from \"./shapes.ts\";\n{text}")),
            ("shapes.ts", shapes.to_owned()),
        ];
        let found = diagnostics(&files.map(|(name, text)| (name.to_owned(), text)));
        found.into_iter().map(|d| (d.0, d.2, d.3)).collect::<Vec<_>>()
    };
    let refused = |line, column| vec![("strict::module-value".to_owned(), line, column)];
    assert_eq!(of("declare function draw(a: unknown): void;\ndraw(shapes);\n"), refused(3, 6));
    assert_eq!(of("export const { area } = shapes;\n"), refused(2, 25));
    assert_eq!(of("export const all = { shapes };\n"), refused(2, 22));
    assert_eq!(of("export const all = { ...shapes };\n"), refused(2, 25));
    assert_eq!(of("export const names = Object.keys(shapes);\n"), refused(2, 34));
    assert_eq!(of("export const has = \"area\" in shapes;\n"), refused(2, 30));
    for text in [
        "export const area = shapes.area + shapes[\"area\"] + (shapes).area;\nshapes.draw();\n",
        "export { shapes };\n",
        "export type All = typeof shapes;\nexport const size: shapes.Size = 1;\n",
    ] {
        assert_eq!(of(text), [], "{text}");
    }
}
