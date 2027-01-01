//! Escape analysis: each program of
//! `crates/rtc-tests/analysis/escape-soundness` breaks into its allocations, one line `<line> <what> <region>` each
//! in its `.expected` file, with one program per row of `contracts/escape-rules.md` at least.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rtc_analysis::Options;
use rtc_analysis::escape::build::{MAX_FUNCTIONS_FOLLOWED, TIMES_FOR_REQUESTS};
use rtc_analysis::escape::graph::Reason;
use rtc_analysis::escape::{Escape, Region, Runs, Versions, analyze, analyze_following};
use rtc_analysis::model::Model;
use rtc_analysis::mono::monomorphize;
use rtc_analysis::parallel::Here;
use rtc_analysis::reach::{Receivers, reach};
use rtc_types::ir::Program;
use rtc_types::{APPLICATION, File, HANDLE, check};

mod support;
mod threads;

use support::program;
use threads::Threads;

fn escape<'p>(program: &'p Program, handlers: &[(usize, String)], nocapture: &[&str]) -> (Model<'p>, Escape) {
    let model = Model::new(program);
    let found = reach(&model, handlers, Receivers::Types);
    let nocapture = nocapture.iter().map(|n| (*n).to_owned()).collect();
    let options = Options { nocapture, ..Options::default() };
    let escape = analyze(&model, &found, handlers, &options, &monomorphize(&model, &found, &Here), &Here);
    (model, escape)
}

/// The line of a byte of `text`, as `rtc-swc` numbers bytes: from 1.
fn line(text: &str, position: u32) -> usize {
    text[..position as usize - 1].matches('\n').count() + 1
}

/// The allocations: line, what is made, region.
fn regions(text: &str, escape: &Escape) -> Vec<String> {
    let show = |((node, kind), allocation): (&(rtc_analysis::model::Node, _), &rtc_analysis::escape::Allocation)| {
        format!("{} {kind:?} {:?}", line(text, node.lo), allocation.region).to_lowercase()
    };
    // The errors a program makes are written in the module of their classes, which comes after its own.
    escape.allocations.iter().filter(|((node, _), _)| node.file == 0).map(show).collect()
}

fn corpus() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/analysis/escape-soundness");
    let entries = std::fs::read_dir(&dir).expect("the corpus").map(|entry| entry.expect("an entry").path());
    let mut out: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|e| e == "ts")).collect();
    out.sort();
    out
}

#[test]
fn every_program_of_the_corpus_has_its_regions() {
    let mut wrong = Vec::new();
    let programs = corpus();
    for path in &programs {
        let text = std::fs::read_to_string(path).expect("a program");
        let expected = std::fs::read_to_string(path.with_extension("expected")).expect("its regions");
        let program = program(&[("main.ts", &text)]);
        let (_, escape) = escape(&program, &[(0, "fetch".to_owned())], &[]);
        let mut found = regions(&text, &escape);
        let mut wanted: Vec<String> = expected.lines().map(str::to_owned).collect();
        found.sort();
        wanted.sort();
        if found != wanted {
            wrong.push(format!("{}:\n  found  {found:?}\n  wanted {wanted:?}", path.display()));
        }
    }
    assert!(programs.len() >= 11);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The place of each allocation of the whole program when a call of a value follows at most `most` functions.
fn followed(program: &Program, most: usize) -> BTreeMap<String, Region> {
    let model = Model::new(program);
    let handlers = [(0, "fetch".to_owned())];
    let found = reach(&model, &handlers, Receivers::Types);
    let mono = monomorphize(&model, &found, &Here);
    let escape = analyze_following(&model, &found, &handlers, &Options::default(), &mono, &Here, most);
    let name = |(node, kind): (&rtc_analysis::model::Node, _)| format!("{} {} {kind:?}", node.file, node.lo);
    escape.allocations.iter().map(|((node, kind), allocation)| (name((node, *kind)), allocation.region)).collect()
}

/// How long what is in `region` may live, at least.
fn rank(region: Region) -> usize {
    [Region::Stack, Region::Arena, Region::Both, Region::Heap].iter().position(|r| *r == region).expect("a region")
}

#[test]
fn to_follow_fewer_functions_never_shortens_a_life() {
    for path in corpus() {
        let text = std::fs::read_to_string(&path).expect("a program");
        let program = program(&[("main.ts", &text)]);
        let all = followed(&program, usize::MAX);
        for most in [0, 1, 2, MAX_FUNCTIONS_FOLLOWED] {
            for (at, region) in followed(&program, most) {
                assert!(
                    rank(region) >= rank(all[&at]),
                    "{}: {at} with {most}: {region:?}, {:?}",
                    path.display(),
                    all[&at]
                );
            }
        }
    }
}

/// A program that calls one of `order`, functions that another function makes, with an object: in the function that the
/// server calls, or in one that this one calls.
fn calls_one_of(order: &[usize], is_root: bool) -> String {
    let (head, tail) = if is_root {
        ("export function fetch", "")
    } else {
        ("function total", "export function fetch(): number { return total(); }\n")
    };
    let made: Vec<String> =
        order.iter().map(|n| format!("  const f{n} = (v: {{ n: number }}) => v.n * {n} + k;\n")).collect();
    let names: Vec<String> = order.iter().map(|n| format!("f{n}")).collect();
    format!(
        "function make(k: number): ((v: {{ n: number }}) => number)[] {{\n{}  return [{}];\n}}\n\
         {head}(): number {{\n  let sum = 0;\n  const all = make(sum);\n\
         \x20 for (const one of all) {{ const given = {{ n: 1 }}; sum += one(given); }}\n  return sum;\n}}\n{tail}",
        made.concat(),
        names.join(", ")
    )
}

#[test]
fn a_call_of_one_of_too_many_functions_is_one_of_a_function_not_known() {
    let decided = |order: &[usize], is_root: bool| {
        let text = calls_one_of(order, is_root);
        let program = program(&[("main.ts", &text)]);
        let at = text.lines().position(|line| line.contains("const given")).expect("the call") + 1;
        decision(&text, &escape(&program, &[(0, "fetch".to_owned())], &[]).1, at, "object")
    };
    // What the server calls follows more of them: a page is made of many functions.
    let all: Vec<usize> = (0..=MAX_FUNCTIONS_FOLLOWED * TIMES_FOR_REQUESTS).collect();
    assert_ne!(decided(&all[1..], true).0, Region::Heap);
    assert_eq!(decided(&all, true), (Region::Heap, Reason::UnknownCall));
    let given = |order: &[usize]| decided(order, false);
    let most: Vec<usize> = (0..MAX_FUNCTIONS_FOLLOWED).collect();
    let more: Vec<usize> = (0..=MAX_FUNCTIONS_FOLLOWED).collect();
    assert_ne!(given(&most).0, Region::Heap);
    assert_eq!(given(&more), (Region::Heap, Reason::UnknownCall));
    // The order in which the functions are written changes nothing.
    for turn in 1..more.len() {
        let turned = |order: &[usize]| [&order[turn % order.len()..], &order[..turn % order.len()]].concat();
        assert_eq!(given(&turned(&most)), given(&most));
        assert_eq!(given(&turned(&more)), given(&more));
    }
    let back = |order: &[usize]| order.iter().rev().copied().collect::<Vec<_>>();
    assert_eq!((given(&back(&most)), given(&back(&more))), (given(&most), given(&more)));
}

/// The region and the reason of the only allocation of kind `kind` at `at` of the program.
fn decision(text: &str, escape: &Escape, at: usize, kind: &str) -> (Region, Reason) {
    let found: Vec<_> = escape
        .allocations
        .iter()
        .filter(|((node, _), _)| node.file == 0)
        .filter(|((node, k), _)| line(text, node.lo) == at && format!("{k:?}").to_lowercase() == kind)
        .map(|(_, a)| (a.region, a.reason))
        .collect();
    assert_eq!(found.len(), 1, "line {at}, {kind}: {found:?}");
    found[0]
}

#[test]
fn each_decision_has_its_reason() {
    let text = concat!(
        "declare function send(v: { n: number }): void;\n",
        "const held: { n: number }[] = [];\n",
        "async function detached(v: { n: number }): Promise<void> { show(v.n); }\n",
        "function give(): { n: number } { return { n: 1 }; }\n",
        "const later: (() => { n: number })[] = [];\n",
        "export function get(): number {\n",
        "  const local = { n: 1 };\n",
        "  held.push({ n: 2 });\n",
        "  send({ n: 3 });\n",
        "  void detached({ n: 4 });\n",
        "  const many = [1];\n",
        "  for (const f of later) { f(); }\n",
        "  later.push(() => ({ n: 5 }));\n",
        "  return local.n + many.length + give().n;\n}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    for (at, kind, region, reason) in [
        (2, "array", Region::Heap, Reason::ModuleBinding),
        (3, "state", Region::Heap, Reason::FloatingPromise),
        (4, "object", Region::Arena, Reason::Caller),
        (7, "object", Region::Stack, Reason::Local),
        (8, "object", Region::Heap, Reason::ModuleBinding),
        (9, "object", Region::Heap, Reason::Native),
        (10, "object", Region::Heap, Reason::FloatingPromise),
        (11, "array", Region::Arena, Reason::Size),
        (13, "object", Region::Heap, Reason::UnknownCaller),
    ] {
        assert_eq!(decision(text, &escape, at, kind), (region, reason), "line {at}");
    }
}

#[test]
fn what_a_type_guard_may_make_again_is_of_the_heap() {
    let text = concat!(
        "function isUser(v: unknown): v is { name: string } { return typeof v === \"object\"; }\n",
        "function isText(v: unknown): v is string { return typeof v === \"string\"; }\n",
        "function isAny(v: unknown): boolean { return v !== null; }\n",
        "function ask(v: unknown, test: (v: unknown) => boolean): boolean { return test(v); }\n",
        "export function run(): boolean {\n",
        "  return ask({ name: \"a\" }, isUser)\n",
        "    || ask({ name: \"b\" }, isText)\n",
        "    || ask({ name: \"c\" }, isAny);\n}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "run".to_owned())], &[]);
    assert_eq!(decision(text, &escape, 6, "object"), (Region::Heap, Reason::Native));
    for at in [7, 8] {
        assert_eq!(decision(text, &escape, at, "object").0, Region::Stack, "line {at}");
    }
}

#[test]
fn a_native_function_declared_not_to_keep_its_arguments_leaves_them_where_they_are() {
    let text = "declare function peek(v: { n: number }): number;\nexport function get(): number {\n  return peek({ n: 1 });\n}\n";
    let program = program(&[("main.ts", text)]);
    let handlers = [(0, "get".to_owned())];
    let (_, kept) = escape(&program, &handlers, &[]);
    assert_eq!(decision(text, &kept, 3, "object"), (Region::Heap, Reason::Native));
    let (_, read) = escape(&program, &handlers, &["peek"]);
    assert_eq!(decision(text, &read, 3, "object"), (Region::Stack, Reason::Local));
}

#[test]
fn code_that_runs_in_both_places_is_compiled_twice_when_it_is_small() {
    let long = "  n = n * 2 + 1;\n".repeat(60);
    let text = format!(
        "function small(): number[] {{ return [1]; }}\nfunction large(): number[] {{\n  let n = 0;\n{long}  return [n];\n}}\nfunction plain(): number {{ return 1; }}\nconst a = small().length + large().length + plain();\nexport function get(): number {{ return small().length + large().length + plain() + a; }}\n"
    );
    let program = program(&[("main.ts", &text)]);
    let (model, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    let versions = |name: &str| {
        let id = model.functions.iter().position(|f| f.name == name).expect("the function");
        escape.functions[&id]
    };
    assert_eq!(versions("small"), Runs { inside: true, outside: true, versions: Versions::Two });
    assert_eq!(versions("large"), Runs { inside: true, outside: true, versions: Versions::Branch });
    assert_eq!(versions("plain"), Runs { inside: true, outside: true, versions: Versions::One });
    assert_eq!(versions("get"), Runs { inside: true, outside: false, versions: Versions::One });
}

#[test]
fn a_program_without_requests_uses_the_heap_and_the_stack() {
    let text = "function f(): number { const o = { n: 1 }; const xs = [o.n]; return xs.length; }\nshow(f());\n";
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[], &[]);
    assert_eq!(decision(text, &escape, 1, "object"), (Region::Stack, Reason::Local));
    assert_eq!(decision(text, &escape, 1, "array"), (Region::Heap, Reason::OutsideRequest));
}

#[test]
fn every_way_to_write_the_handler_is_a_request() {
    const FETCH: &str = "fetch(): Response { return new Response(`${make().length}`); }";
    for (handler, region) in [
        ("export default { fetch: () => new Response(`${make().length}`) };", Region::Arena),
        ("export default { fetch: function () { return new Response(`${make().length}`); } };", Region::Arena),
        ("export default { \"fetch\"() { return new Response(`${make().length}`); } };", Region::Arena),
        ("export default { FETCH, port: 1 };", Region::Arena),
        ("const app = { FETCH };\nexport default app;", Region::Arena),
        ("const app = { FETCH };\nexport { app as default };", Region::Arena),
        ("class App { FETCH }\nexport default new App();", Region::Arena),
        ("export default { fetch: run };\nfunction run() { return new Response(`${make().length}`); }", Region::Both),
        // Others may get the object, or the function.
        ("const app = { FETCH };\nexport default app;\nexport const other = [app];", Region::Both),
        ("const app = { FETCH };\napp.fetch();\nexport default app;", Region::Both),
        ("export default { FETCH, other(this: object) { return this; } };", Region::Both),
        ("export default { FETCH, other(this: object) { return () => this; } };", Region::Both),
        ("export default { ...{ n: 1 }, FETCH };", Region::Both),
    ] {
        let handler = handler.replace("FETCH", FETCH);
        let text = format!("function make(): number[] {{ return [1]; }}\n{handler}\nexport const x = 1;\n");
        let program = program(&[("main.ts", &text)]);
        let (_, escape) = escape(&program, &served(&program), &[]);
        assert_eq!(decision(&text, &escape, 1, "array").0, region, "{handler}");
    }
}

#[test]
fn what_another_module_gets_is_of_no_request_only() {
    let main = "function make(): number[] { return [1]; }\nexport default { fetch: () => new Response(`${make().length}`) };\n";
    for (other, region) in [
        ("export const x = 1;", Region::Arena),
        ("import app from \"./main.ts\";\nexport const x = [app];", Region::Both),
        ("import * as main from \"./main.ts\";\nexport const x = [main.default];", Region::Both),
    ] {
        let program = program(&[("main.ts", main), ("other.ts", other)]);
        let (_, escape) = escape(&program, &served(&program), &[]);
        assert_eq!(decision(main, &escape, 1, "array").0, region, "{other}");
    }
}

/// What the server calls in an application.
fn served(program: &Program) -> Vec<(usize, String)> {
    let application = program.modules.iter().find(|module| module.name == APPLICATION).expect("an application");
    vec![(application.file, HANDLE.to_owned())]
}

/// The regions of the allocations of line 2 of a program whose first line is `prelude` and whose handler is `body`.
fn handler_line(prelude: &str, body: &str) -> Vec<String> {
    let text = format!("{prelude}\nexport function handle(): unknown {{ {body} }}\n");
    let program = program(&[("main.tsx", &text)]);
    let (_, escape) = escape(&program, &[(0, HANDLE.to_owned())], &[]);
    regions(&text, &escape).into_iter().filter(|r| r.starts_with("2 ") && r != "2 object heap").collect()
}

#[test]
fn every_kind_of_expression_carries_its_values() {
    let global = "let g: unknown; const list: unknown[] = []; list.push(g);";
    check_lines(
        global,
        &[
            ("const a = [1]; g = (a.push(2), a); return 0;", vec!["2 array heap"]),
            ("const a = [1]; g = a.length > 0 ? a : null; return 0;", vec!["2 array heap"]),
            ("const a = [1]; g = null ?? a; return 0;", vec!["2 array heap"]),
            ("const a = [1]; g ??= a; return 0;", vec!["2 array heap"]),
            ("const a = [1]; g = a as unknown; return 0;", vec!["2 array heap"]),
            ("const a = [1]; g = (a!)!; return 0;", vec!["2 array heap"]),
            ("const a = [1]; g = a satisfies unknown; return 0;", vec!["2 array heap"]),
            ("let s = \"\"; s += \"x\" + `${list.length}`; return s.length;", vec!["2 string arena"; 3]),
            ("const r = /a/; return r.test(\"a\");", vec!["2 instance stack"]),
            ("const b = -(2n * 3n); return b > 1n;", vec!["2 native arena"; 2]),
            (
                "label: { if (list.length > 0) { g = [1]; break label; } else { g = 1; } } return 0;",
                vec!["2 array heap"],
            ),
            ("switch (list.length) { case 1: g = [1]; break; default: g = 2; } return 0;", vec!["2 array heap"]),
            ("let i = 0; while (i < 1) { i++; g = [1]; } do { i--; } while (i > 0); return 0;", vec!["2 array heap"]),
            ("try { g = 1; } finally { g = [1]; } return 0;", vec!["2 array heap"]),
            (
                "const k = Math.random(); const f = function me(n: number): number { return n > 1 ? me(n - 1) : k; }; return f(k);",
                vec!["2 closure arena"],
            ),
            (
                "const xs = [[1]]; const ys = [...xs]; g = ys[0]; return 0;",
                vec!["2 array arena", "2 array heap", "2 array arena"],
            ),
        ],
    );
}

#[test]
fn the_caller_makes_the_array_of_a_rest_parameter() {
    let global = "let g: unknown; const list: unknown[] = []; list.push(g); \
                  function keep(...xs: number[][]) { g = xs; } function count(...xs: number[][]) { return xs.length; } \
                  class Keeps { n = 1; constructor(...xs: number[][]) { g = xs; } } class Derived extends Keeps {}";
    check_lines(
        global,
        &[
            ("const f = (...xs: number[][]) => { g = xs; }; f([1], [2]); return 0;", vec!["2 array heap"; 3]),
            ("const f = (...xs: number[]) => xs.length; return f(...[1, 2]);", vec!["2 array arena"; 2]),
            ("keep([1]); return 0;", vec!["2 array heap"; 2]),
            ("return count([1]);", vec!["2 array arena"; 2]),
            (
                "return new Keeps([1]).n + new Derived([1]).n;",
                vec![
                    "2 instance stack",
                    "2 instance stack",
                    "2 array heap",
                    "2 array heap",
                    "2 array heap",
                    "2 array heap",
                ],
            ),
            (
                "const call = (f: (...xs: number[][]) => void) => { f([1]); }; call((...xs) => { g = xs; }); return 0;",
                vec!["2 array heap"; 2],
            ),
            (
                "const call = (f: (...xs: number[][]) => void) => { f([1]); }; call((...xs) => { xs.pop(); }); return 0;",
                vec!["2 array arena"; 2],
            ),
            (
                "const f: (...xs: number[][]) => void = (a, b) => { g = b; }; f([1], [2]); return 0;",
                vec!["2 array heap", "2 array heap", "2 array arena"],
            ),
            // The type of `xs` is a tuple, which the function makes.
            ("const f: (a: number[]) => void = (...xs) => { g = xs; }; f([1]); return 0;", vec!["2 array heap"; 2]),
        ],
    );
}

/// Checks the allocations of each handler, whose body is given, in a module that starts with `global`.
fn check_lines(global: &str, cases: &[(&str, Vec<&str>)]) {
    for (body, expected) in cases {
        let mut found = handler_line(global, body);
        found.sort();
        let mut expected = expected.clone();
        expected.sort_unstable();
        assert_eq!(found, expected, "{body}");
    }
}

#[test]
fn an_iterator_runs_the_code_of_its_object() {
    let global = "let g: unknown; const list: unknown[] = []; list.push(g); type Step = { done: boolean; value: number[] }; \
                  class Kept { [Symbol.iterator](): Kept { g = this; return this; } next(): Step { throw new Error(); } } \
                  class Closed { [Symbol.iterator](): Closed { return this; } next(): Step { throw new Error(); } return(): Step { g = this; throw new Error(); } } \
                  class Free { [Symbol.iterator](): Free { return this; } next(): Step { throw new Error(); } } \
                  function count(...xs: number[][]) { return xs.length; }";
    check_lines(
        global,
        &[
            ("for (const x of new Kept()) x.pop(); return 0;", vec!["2 instance heap"]),
            ("const [x] = new Kept(); return x?.length;", vec!["2 instance heap"]),
            ("const xs = [...new Kept()]; return xs.length;", vec!["2 instance heap", "2 array arena"]),
            ("return count(...new Kept());", vec!["2 instance heap", "2 array arena", "2 array arena"]),
            ("let x: number[] | undefined; [x] = new Kept(); return x?.length;", vec!["2 instance heap"]),
            ("const [x] = new Closed(); return x?.length;", vec!["2 instance heap"]),
            ("const [x] = new Free(); return x?.length;", vec!["2 instance stack"]),
            ("const f = ([x]: Kept) => x?.length; return f(new Kept());", vec!["2 instance heap"]),
        ],
    );
}

#[test]
fn a_computed_key_runs_every_member_it_may_name() {
    let global = "let g: unknown; const list: unknown[] = []; list.push(g); type Way = \"free\" | \"kept\"; let way: Way = \"kept\"; \
                  const o = { free(x: number[]) { return x.length; }, kept(x: number[]) { g = x; return 1; } }; \
                  class C { static free(x: number[]) { return x.length; } static kept(x: number[]) { g = x; return 1; } \
                  get part(): number[] { return [1]; } get held(): number[] { g = this; return [2]; } }";
    check_lines(
        global,
        &[
            ("return o[way]([1]);", vec!["2 array heap"]),
            ("return C[way]([1]);", vec!["2 array heap"]),
            ("return C[\"free\"]([1]);", vec!["2 array arena"]),
            ("const k = \"part\" as \"part\" | \"held\"; return new C()[k].length;", vec!["2 instance heap"]),
            (
                "const k = \"part\" as \"part\" | \"held\"; const { [k]: x } = new C(); return x.length;",
                vec!["2 instance heap"],
            ),
        ],
    );
}

#[test]
fn what_one_caller_keeps_decides_for_the_arguments_of_all() {
    let global = "let g: unknown; const list: unknown[] = []; list.push(g); type Box = { x: number[] }; \
                  function box(x: number[]): Box { return { x }; } function deep(x: number[]): Box { return box(x); } \
                  function same(x: number[]): number[] { return x; } function put(b: Box, x: number[]): void { b.x = x; }";
    check_lines(
        global,
        &[
            ("g = box([1]); return box([2]).x.length;", vec!["2 array heap"; 2]),
            ("g = deep([1]); const b = box([2]); b.x = [3]; return b.x.length;", vec!["2 array heap"; 3]),
            ("const b = box([2]); b.x = [3]; return b.x.length;", vec!["2 array arena"; 2]),
            ("g = same([1]); return same([2]).length;", vec!["2 array heap", "2 array arena"]),
            ("const b = box([1]); put(b, [2]); g = box([3]); return b.x.length;", vec!["2 array heap"; 3]),
        ],
    );
}

#[test]
fn a_large_program_is_analysed_in_any_number_of_threads_alike() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modules-200/src");
    let mut files = Vec::new();
    let mut folders = vec![dir.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "ts" || e == "tsx") {
                let name = path.strip_prefix(&dir).expect("inside").to_string_lossy().into_owned();
                files.push((name, std::fs::read_to_string(&path).expect("a module")));
            }
        }
    }
    files.sort();
    let files: Vec<File<'_>> = files.iter().map(|(name, text)| File { name, text }).collect();
    let program = check(&files).link().program;
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let mono = monomorphize(&model, &found, &Here);
    let one = analyze(&model, &found, &[], &Options::default(), &mono, &Here);
    assert!(one.functions.len() > 200, "{}", one.functions.len());
    assert_eq!(one, analyze(&model, &found, &[], &Options::default(), &mono, &Threads(7)));
}

#[test]
fn what_a_callback_returns_is_not_what_it_throws() {
    let text = concat!(
        "class Held extends Error { constructor(readonly held: { n: number }) { super(); } } const seen: unknown[] = [];\n",
        "function check(n: number): void { if (n > 9) { const e = new RangeError(\"no\"); seen.push(e); throw e; } }\n",
        "function each<T>(make: () => T): T { return make(); }\n",
        "export function get(): number {\n",
        "  check(1);\n",
        "  return each(() => ({ n: 1 })).n;\n",
        "}\n",
        "export function thrown(): number {\n",
        "  try { return each((): number => { throw new Held({ n: 1 }); }); } catch (e) { seen.push(e); return 0; }\n",
        "}\n",
    );
    let program = program(&[("main.ts", text)]);
    let handlers = ["get", "thrown"].map(|name| (0, name.to_owned()));
    let (_, escape) = escape(&program, &handlers, &[]);
    assert_eq!(decision(text, &escape, 6, "object"), (Region::Arena, Reason::Caller));
    assert_eq!(decision(text, &escape, 9, "object").0, Region::Heap);
}

#[test]
fn an_error_that_leaves_by_the_end_of_a_using_is_in_the_heap() {
    // The runtime makes a `SuppressedError` there, which holds it and the error of the disposal.
    let text = concat!(
        "class D { [Symbol.dispose](): void {\n",
        "  throw new Error(\"disposal\");\n",
        "} }\n",
        "export function get(): void {\n",
        "  try {\n",
        "    WHERE {\n",
        "      throw new RangeError(\"body\");\n",
        "    }\n",
        "  } catch (error) { void error; }\n",
        "}\n",
        "export function plain(): void {\n",
        "  try {\n",
        "    throw new RangeError(\"alone\");\n",
        "  } catch (error) { void error; }\n",
        "}\n",
    );
    for held in ["using d = new D();", "for (using d = new D(); ;)", "for (using d of [new D()])"] {
        let text = text.replace("WHERE", held);
        let program = program(&[("main.ts", &text)]);
        let handlers = ["get", "plain"].map(|name| (0, name.to_owned()));
        let (_, escape) = escape(&program, &handlers, &[]);
        assert_eq!(decision(&text, &escape, 2, "instance").0, Region::Heap, "{held}");
        assert_eq!(decision(&text, &escape, 7, "instance").0, Region::Heap, "{held}");
        assert_ne!(decision(&text, &escape, 13, "instance").0, Region::Heap, "{held}");
    }
}

#[test]
fn a_field_of_another_class_is_not_the_method_of_the_same_name() {
    let text = concat!(
        "class Lazy { constructor(private readonly read: () => number) {} get(): number { return this.read(); } }\n",
        "class Page { #text = \"a\"; read(): string { return this.#text; } }\n",
        "const lazy = new Lazy(() => 1);\n",
        "export function get(): number {\n",
        "  const page = new Page();\n",
        "  return page.read().length + lazy.get();\n",
        "}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    assert_ne!(decision(text, &escape, 5, "instance").0, Region::Heap);
}

#[test]
fn a_text_in_json_reads_its_value_unless_a_method_of_it_keeps_it() {
    let text = concat!(
        "const seen: Kept[] = [];\n",
        "class Kept { n = 1; toJSON(): number { seen.push(this); return this.n; } }\n",
        "export function plain(): string { return JSON.stringify({ a: 1 }); }\n",
        "export function inside(): string { return JSON.stringify([new Kept()]); }\n",
    );
    let plain = text.replace("seen.push(this); ", "");
    let handlers = ["plain", "inside"].map(|name| (0, name.to_owned()));
    for (text, region) in [(plain.as_str(), Region::Arena), (text, Region::Heap)] {
        let program = program(&[("main.ts", text)]);
        let (_, escape) = escape(&program, &handlers, &[]);
        assert_eq!(decision(text, &escape, 4, "instance").0, region, "{text}");
    }
}

#[test]
fn a_method_of_a_class_without_instances_keeps_nothing() {
    let text = concat!(
        "class Log { #lines: string[] = []; add(line: Line): void { this.#lines.push(line.text); } }\n",
        "class Line { #log: Log | undefined; constructor(readonly text: string) {} end(): void { this.#log?.add(this); } }\n",
        "export function get(): number {\n",
        "  const line = new Line(\"a\");\n",
        "  line.end();\n",
        "  return line.text.length;\n",
        "}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    assert_ne!(decision(text, &escape, 4, "instance").0, Region::Heap);
}

#[test]
fn objects_that_hold_the_same_text_share_nothing_else() {
    let text = concat!(
        "const usual = \"en\";\n",
        "const seen: Page[] = [];\n",
        "class Page { readonly parts: number[] = []; constructor(readonly name: string) {} }\n",
        "export function get(): number {\n",
        "  const kept = new Page(usual);\n",
        "  seen.push(kept);\n",
        "  const own = new Page(kept.name);\n",
        "  own.parts.push(1);\n",
        "  return own.name.length;\n",
        "}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    assert_eq!(decision(text, &escape, 5, "instance").0, Region::Heap);
    assert_ne!(decision(text, &escape, 7, "instance").0, Region::Heap);
}

#[test]
fn a_function_of_a_literal_is_not_the_method_of_a_class_with_private_members() {
    let text = concat!(
        "class Cart {\n",
        "  #names: { value: string }[];\n",
        "  constructor(names: { value: string }[]) { this.#names = names; }\n",
        "  names(): { value: string }[] { return this.#names; }\n",
        "  get size(): number { return this.#names.length; }\n",
        "  all(): number { return this.names().length + this.size; }\n",
        "}\n",
        "export function get(): number {\n",
        "  const empty = { names: (): number => 0, get size(): number { return 0; } };\n",
        "  const cart = new Cart([{ value: \"a\" }]);\n",
        "  return cart.all() + empty.names() + empty.size;\n",
        "}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    assert_ne!(decision(text, &escape, 10, "instance").0, Region::Heap);
    assert_ne!(decision(text, &escape, 10, "object").0, Region::Heap);
}

#[test]
fn the_error_of_a_promise_lives_as_long_as_the_promise() {
    let text = concat!(
        "const KEPT = { n: 0 };\n",
        "class Refused extends Error {}\n",
        "async function kept(n: number): Promise<{ n: number }> { if (n > 1) { throw new Refused(\"no\"); } return { n }; }\n",
        "async function used(n: number): Promise<{ n: number }> { if (n > 1) { throw new Refused(\"no\"); } return { n }; }\n",
        "async function either(n: number): Promise<{ n: number }> { return n === 0 ? KEPT : kept(n); }\n",
        "export async function get(): Promise<number> {\n",
        "  try { return (await either(2)).n + (await used(2)).n; } catch { return 0; }\n",
        "}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    let found = regions(text, &escape);
    let of_line = |line: &str| -> Vec<&str> { found.iter().filter_map(|region| region.strip_prefix(line)).collect() };
    assert_eq!(of_line("3 "), ["state arena", "promise heap", "instance heap", "object heap"]);
    assert_eq!(of_line("4 "), ["state arena", "promise arena", "instance arena", "object arena"]);
}

#[test]
fn a_promise_that_fails_calls_no_method_of_the_program() {
    let text = concat!(
        "class Tool { make(size: number): number[] { return [size]; } }\n",
        "function work(size: number): Promise<number> {\n",
        "  return new Promise((resolve, reject) => {\n",
        "    if (size > 2) { reject(new Error(\"large\")); } else { resolve(size); }\n",
        "  });\n",
        "}\n",
        "export async function get(): Promise<number> {\n",
        "  return new Tool().make(await work(1)).length;\n",
        "}\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, escape) = escape(&program, &[(0, "get".to_owned())], &[]);
    assert_ne!(decision(text, &escape, 1, "array").0, Region::Heap);
}

/// The region of the object that a program gives to `has` of a `WeakSet`, with one more value of the type made by
/// `more` and `module` as another file.
fn region_given_to_has(more: &str, module: &str) -> Region {
    let text = concat!(
        "import { keep, others, own } from \"./own.ts\";\n",
        "function ask(set: WeakSet<object>): boolean { return set.has({ n: 1 }); }\n",
        "export function fetch(): unknown { ask(new WeakSet<object>()); MORE return [keep, others, own].length; }\n",
    );
    let text = text.replace("MORE", more);
    let own = concat!(
        "const kept: object[] = [];\n",
        "export const keep = (value: object): boolean => { kept.push(value); return true; };\n",
        "export const others = { add: () => new WeakSet<object>(), delete: () => false, [Symbol.toStringTag]: \"\" };\n",
    );
    let program = program(&[("main.ts", &text), ("own.ts", &format!("{own}{module}\n"))]);
    let (_, escape) = escape(&program, &[(0, "fetch".to_owned())], &[]);
    decision(&text, &escape, 2, "object").0
}

/// The other file of a program without a value of the interface in it.
const NO_OWN: &str = "export const own = 0;";

#[test]
fn a_set_that_no_literal_can_be_keeps_nothing_it_is_asked_for() {
    assert_eq!(region_given_to_has("", NO_OWN), Region::Stack);
}

#[test]
fn every_way_to_write_an_object_of_a_library_interface_may_keep_what_it_is_given() {
    let cases = [
        "ask({ ...others, has: keep });",
        "const has = keep; ask({ ...others, has });",
        "const part = { has: keep }; ask({ ...others, ...part });",
        "ask({ ...others, has(value: object): boolean { return keep(value); } });",
        "ask({ ...others, get has() { return keep; } });",
        "const name = \"has\"; ask({ ...others, [name]: keep });",
        "class Part { has = keep; } ask({ ...others, ...new Part() });",
        "class Own implements WeakSet<object> { [Symbol.toStringTag] = \"\"; add(): this { return this; } \
         delete(): boolean { return false; } has(value: object): boolean { return keep(value); } } ask(new Own());",
        "class Own implements WeakSet<object> { [Symbol.toStringTag] = \"\"; add(): this { return this; } \
         delete(): boolean { return false; } has = keep; } ask(new Own());",
        "const late: { has?: (value: object) => boolean } = {}; late.has = keep; \
         ask({ ...others, has: late.has ?? keep });",
    ];
    let wrong: Vec<_> = cases.into_iter().filter(|case| region_given_to_has(case, NO_OWN) != Region::Heap).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let module = "export const own: WeakSet<object> = { ...others, has: keep };";
    assert_eq!(region_given_to_has("ask(own);", module), Region::Heap);
}

#[test]
fn a_literal_with_the_fields_of_an_instance_may_keep_what_it_is_given() {
    let copies = ["{ ...new Part() }", "Object.assign({}, new Part())", "rest(new Part())"];
    for copy in copies {
        let text = concat!(
            "interface Keeper { keep(value: object): void }\n",
            "function give(to: Keeper): void { to.keep({ n: 1 }); }\n",
            "const kept: object[] = [];\n",
            "class Part { size = 1; keep = (value: object): void => { kept.push(value); }; }\n",
            "function rest(part: Part): Keeper { const { size, ...others } = part; return size > 0 ? others : part; }\n",
            "export function fetch(): unknown { give(COPY); return kept.length; }\n",
        );
        let text = text.replace("COPY", copy);
        let program = program(&[("main.ts", &text)]);
        let (_, escape) = escape(&program, &[(0, "fetch".to_owned())], &[]);
        assert_eq!(decision(&text, &escape, 2, "object").0, Region::Heap, "{copy}");
    }
}

/// The regions of the allocations of the library, by their place in its files, in a program that fills a `Map` and does
/// `more`.
fn library_regions(more: &str) -> BTreeMap<String, Region> {
    let text = concat!(
        "export function fetch(): unknown {\n",
        "  const map = new Map<object, number>();\n",
        "  const key = {};\n",
        "  map.set(key, 1);\n",
        "  MORE\n",
        "  return map.size;\n",
        "}\n",
    );
    let program = program(&[("main.ts", &text.replace("MORE", more))]);
    let (_, escape) = escape(&program, &[(0, "fetch".to_owned())], &[]);
    let of_library = escape.allocations.iter().filter(|((node, _), _)| node.file != 0);
    // The number of a file depends on which others the program needs.
    let place = |(node, kind): &(rtc_analysis::model::Node, _)| format!("{}..{} {kind:?}", node.lo, node.hi);
    of_library.map(|(at, allocation)| (place(at), allocation.region)).collect()
}

#[test]
fn the_tables_of_a_map_go_to_the_heap_in_a_program_with_a_weak_map() {
    // TypeScript takes a `Map` where a `WeakMap` is asked for, and a `Map` holds its keys. So what is written in a
    // `WeakMap`, by its constructor too, may be written in every `Map` of the program.
    let alone = library_regions("");
    let beside = library_regions("const weak = new WeakMap<object, number>(); weak.set(key, 1);");
    let to_heap = alone.iter().filter(|(_, region)| **region != Region::Heap);
    let moved = to_heap.filter(|(at, _)| beside.get(*at) == Some(&Region::Heap)).count();
    assert!(moved > 0, "{alone:#?}\n{beside:#?}");
}

/// Where `filter` of the library makes its array when the program is `text`: in its usual version, and in the one for
/// requests when it has both.
fn regions_of_filter(text: &str) -> (Region, Option<Region>) {
    let program = program(&[("main.ts", text)]);
    let (model, escape) = escape(&program, &[(0, "fetch".to_owned())], &[]);
    let filter = |function: usize| {
        let info = &model.functions[function];
        info.name == "filter"
            && program.modules.iter().any(|m| m.file == info.node.file && m.name == "rt:lang/array.ts")
    };
    let found = |allocations: &BTreeMap<_, rtc_analysis::escape::Allocation>| {
        allocations.values().find(|allocation| filter(allocation.function)).map(|allocation| allocation.region)
    };
    let versions = &escape.for_requests;
    assert_eq!(versions.functions.iter().any(|id| filter(*id)), found(&versions.allocations).is_some());
    (found(&escape.allocations).expect("the usual version"), found(&versions.allocations))
}

#[test]
fn a_function_of_the_library_has_a_version_for_requests_when_some_call_keeps_what_it_makes_and_another_does_not() {
    const ENDS: &str = "[1, 2].filter((n) => n > 1).length";
    const KEPT: &str = "(kept = [{ n: 1 }].filter((one) => one.n > 1)).length";
    let given = |parts: &[&str]| {
        let sum = parts.join(" + ");
        regions_of_filter(&format!(
            "let kept: {{ n: number }}[] = [];\nexport function fetch(): number {{ return {sum} + kept.length; }}\n"
        ))
    };
    assert_eq!(given(&[ENDS]), (Region::Arena, None));
    assert_eq!(given(&[KEPT]), (Region::Heap, None));
    assert_eq!(given(&[ENDS, KEPT]), (Region::Heap, Some(Region::Arena)));
    assert_eq!(given(&[KEPT, ENDS]), (Region::Heap, Some(Region::Arena)));
}
