//! A server that writes to a variable of a module which nothing reads, in each request: what it writes is in the arena of
//! the request, so the code must not leave its address in the variable, which the collector goes over once the arena ends.

mod requests;

use requests::{answer, compiled};
use rtc_codegen_common::backend::BuildMode;
use rtc_ir::printer::print;

const REQUESTS: usize = 200;

const PROGRAM: &str = r#"
interface Page { readonly path: string; readonly lines: string[] }

let asked = 0;
let length = 0;
let last: Page | null = null;
let first: Page = lasting(0);
let each: string | null = null;
let kept: Page | null = null;
let current: Page | null = null;

function page(id: number): Page {
  const lines: string[] = [];
  for (let line = 0; line < 20; line += 1) {
    lines.push(`line ${line} of ${id}`);
  }
  return { path: `/pages/${id}`, lines };
}

/** The same for what outlives its request, so that the pages of the others need not. */
function lasting(id: number): Page {
  return { path: `/pages/${id}`, lines: [`first of ${id}`, `last of ${id}`] };
}

/** Gives the variable its old value back, and nothing else reads it. */
function within(made: Page): number {
  const old = current;
  current = made;
  try {
    return made.lines.length;
  } finally {
    current = old;
  }
}

export function request(): void {
  asked += 1;
  const made = page(asked);
  last = made;
  for (each of made.lines) {
    length += 0;
  }
  length += within(made) + (first = page(asked)).lines.length;
}

export function keep(): void {
  kept = lasting(asked);
}

export function told(): string {
  return `${asked} ${length} ${kept?.path ?? "none"} ${kept?.lines[1] ?? "none"}`;
}
"#;

const HANDLERS: [&str; 3] = ["request", "keep", "told"];

/// How many times the code of `text` stores in the variable `name` of the module.
fn stores(text: &str, name: &str) -> usize {
    let mark = format!(" @main.ts#{name}:");
    let line = text.lines().find(|line| line.starts_with("global ") && line.contains(&mark)).expect("the variable");
    let number = line.split(' ').nth(1).expect("its number");
    text.matches(&format!("store_global {number}, ")).count()
}

#[test]
fn a_variable_that_nothing_reads_holds_nothing_of_a_request_that_ended() {
    let program = compiled(PROGRAM, &[], &HANDLERS, false, BuildMode::Development);
    let text: String = program.modules.iter().map(print).collect();
    assert!(text.contains("alloc_arena"), "a request has objects in its arena");
    assert_eq!(["last", "first", "each", "current"].map(|name| stores(&text, name)), [0; 4]);
    assert!(stores(&text, "kept") > 0);
    let expected = format!("{REQUESTS} {} /pages/{REQUESTS} last of {REQUESTS}", REQUESTS * 40);
    assert_eq!(answer(program, BuildMode::Development, &HANDLERS[..2], REQUESTS, HANDLERS[2]), expected);
}

#[test]
fn a_debugger_sees_what_a_variable_that_nothing_reads_has() {
    let program = compiled(PROGRAM, &[], &HANDLERS, true, BuildMode::Development);
    let text: String = program.modules.iter().map(print).collect();
    assert!(["last", "first", "each", "current"].iter().all(|name| stores(&text, name) > 0));
}
