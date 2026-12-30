//! The reads of narrowed places: which ones find the value that the condition before them saw, and which
//! ones ask it.

use rtc_analysis::parallel::Here;
use rtc_analysis::stale::Reading;
use rtc_analysis::{Options, analyze};

mod support;

use support::program;

const TYPES: &str = "interface Item { name: string }
class Box {
  item: Item | undefined;
  readonly fixed: Item | undefined;
  other = 0;
  constructor(item: Item | undefined) { this.item = item; this.fixed = item; }
  clear(): void { this.item = undefined; }
  look(): number { return this.other; }
}
let shared: Item | undefined = { name: \"s\" };
function reset(): void { shared = undefined; }
function one(n: number): number { return n + 1; }
async function later(): Promise<void> { await null; }
";

/// How the last read of `place` in a function with the statements `body` takes its value.
fn last(place: &str, body: &str) -> Reading {
    let head = format!("{TYPES}export async function f(box: Box, items: (Item | undefined)[], n: number) {{\n");
    let text = format!("{head}{body}\n}}\nvoid f(new Box(shared), [], 1); reset(); void later();\n");
    let inside = head.len()..head.len() + body.len();
    let program = program(&[("main.ts", &text)]);
    let analysis = analyze(&program, &Options::default(), &Here);
    let mut reads: Vec<(usize, usize)> = program
        .narrowed_reads()
        .map(|(file, span, _)| (file, span))
        .filter(|(file, _)| program.module(*file).is_some_and(|module| module.name == "main.ts"))
        .map(|(_, span)| (span.lo.0 as usize, span.hi.0 as usize))
        .filter(|(low, high)| {
            let start = base(&program);
            text.get(low - start..high - start) == Some(place) && inside.contains(&(low - start))
        })
        .collect();
    reads.sort_unstable();
    let (low, high) = *reads.last().expect("a narrowed read of the place");
    let found = program.narrowed_reads().find(|(_, span, _)| (span.lo.0 as usize, span.hi.0 as usize) == (low, high));
    let (file, span, _) = found.expect("the read");
    analysis.stale.reading(file, span)
}

/// Where the text of the program starts among the positions of the spans.
fn base(program: &rtc_types::ir::Program) -> usize {
    let module = program.modules.iter().find(|module| module.name == "main.ts").expect("the module");
    module.ast.span.lo.0 as usize
}

#[track_caller]
fn is(expected: Reading, place: &str, bodies: &[&str]) {
    for body in bodies {
        assert_eq!(last(place, body), expected, "{body}");
    }
}

#[test]
fn a_read_after_nothing_that_writes_the_place_is_sure() {
    is(
        Reading::Sure,
        "box.item",
        &[
            "if (box.item) { box.item.name; }",
            "if (box.item !== undefined && n > 1) { box.other = 2; box.item.name; }",
            "if (!box.item) { return; } one(n); box.item.name;",
            "if (box.item) { box.look(); box.item.name; }",
            "box.item = { name: \"a\" }; box.item.name;",
            "while (box.item) { box.item.name; n += 1; }",
        ],
    );
}

#[test]
fn a_property_that_only_its_constructor_writes_is_sure_after_any_call_and_wait() {
    is(Reading::Sure, "box.fixed", &["if (box.fixed) { box.clear(); box.fixed.name; }"]);
}

#[test]
fn a_read_after_a_call_or_a_wait_that_may_write_the_place_is_asked() {
    is(
        Reading::Asked,
        "box.item",
        &[
            "if (box.item) { box.clear(); box.item.name; }",
            "if (box.item) { await later(); box.item.name; }",
            "if (box.item) { items.forEach(() => box.clear()); box.item.name; }",
            "if (box.item) { for (const x of items) { box.item.name; box.clear(); } }",
            "if (box.item) { try { box.clear(); } finally { box.item.name; } }",
        ],
    );
}

#[test]
fn another_way_to_the_same_property_makes_the_read_asked() {
    is(Reading::Asked, "box.item", &["const same = box; if (box.item) { same.item = undefined; box.item.name; }"]);
}

#[test]
fn a_variable_that_another_function_assigns_is_asked_after_a_call() {
    is(Reading::Asked, "shared", &["if (shared) { reset(); shared.name; }"]);
    is(Reading::Sure, "shared", &["if (shared) { one(n); shared.name; }"]);
}

#[test]
fn an_element_is_asked_after_a_write_of_another() {
    is(Reading::Asked, "items[0]", &["if (items[0]) { items[n] = undefined; items[0].name; }"]);
    is(Reading::Sure, "items[0]", &["if (items[0]) { items[0].name; }"]);
}

#[test]
fn a_condition_only_tests_what_it_reads() {
    is(Reading::Tested, "box.item", &["if (box.item) { box.clear(); if (box.item) { one(n); } }"]);
    is(Reading::Asked, "box.item", &["if (box.item) { box.clear(); if (box.item) { box.item.name; } }"]);
}
