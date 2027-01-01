//! Requests whose values go through a list that the compiler makes, or come from an assignment that keeps what was there:
//! nothing of the arena or of the frame of a function stays in the heap.

mod requests;

use requests::{Module, answer, compiled};
use rtc_codegen_common::backend::BuildMode;

const REQUESTS: usize = 50;

const PROGRAM: &str = r#"
import { fieldValues } from "./native.ts";

interface Row { name: string; age: number }
interface Box { n: number }

class Base {
  last: Box | undefined = undefined;
  set next(box: Box) {
    this.last = box;
  }
}

class Derived extends Base {
  take(boxes: Box[], n: number): void {
    [super.next = { n }] = boxes;
  }
}

let asked = 0;
let length = 0;
const kept: Box[] = [];
const shared = new Derived();

function given(is: boolean, n: number): Box {
  let box: Box | undefined = is ? { n } : undefined;
  return (box ??= { n: -1 });
}

class Shared {
  static last: Box | undefined = undefined;
}

class Counter {
  count = 0;
  get total(): number {
    return this.count;
  }
  set total(value: number) {
    this.count = value;
    counters.push(this);
  }
  toString(): string {
    counters.push(this);
    return "";
  }
}
const counters: Counter[] = [];
const failures: Error[] = [];

function counterOf(count: number): Counter {
  const counter = new Counter();
  counter.count = count;
  return counter;
}

function countOf(cause: unknown): number {
  return cause instanceof Counter ? cause.count : 0;
}

function overwritten(depth: number): number {
  return depth === 0 ? 0 : overwritten(depth - 1) + 1;
}

export function fields(): void {
  asked += 1;
  const row: Row = { name: `the name of the request ${asked}`, age: asked };
  length += fieldValues<Row>(row).length;
}

export function groups(): void {
  const texts: string[] = `the-request-${asked}`.match(/(\w+)-(\w+)/) ?? [];
  length += texts.length;
}

export function assigned(): void {
  kept.push(given(true, asked));
  overwritten(20);
}

export function patterns(): void {
  shared.take([], asked);
  overwritten(20);
}

export function statics(): void {
  Shared.last = { n: asked };
  overwritten(20);
}

export function counted(): void {
  const counter = new Counter();
  counter.total++;
  let text = "";
  text += new Counter();
  length += text.length;
  overwritten(20);
}

export function caused(): void {
  failures.push(new Error("given", { cause: counterOf(asked) }));
  const failure = new Error("assigned");
  failure.cause = counterOf(asked);
  failures.push(failure);
  overwritten(20);
}

export function told(): string {
  const counts = counters.reduce((sum, counter) => sum + counter.count, 0);
  const causes = failures.reduce((sum, failure) => sum + countOf(failure.cause), 0);
  const last = [kept.at(-1)?.n, shared.last?.n, Shared.last?.n, counters.length, counts, causes].join(" ");
  return `${length} ${kept.reduce((sum, box) => sum + box.n, 0)} ${last}`;
}
"#;

const HANDLERS: [&str; 8] = ["fields", "groups", "assigned", "patterns", "statics", "counted", "caused", "told"];
/// What the program needs of the library.
const LIBRARY: [Module; 2] = [
    ("./native.ts", "rt:encoding/native.ts", include_str!("../../../std/encoding/native.ts")),
    ("../bytes/native.ts", "rt:bytes/native.ts", include_str!("../../../std/bytes/native.ts")),
];

#[test]
fn what_a_request_leaves_outlives_it() {
    let program = compiled(PROGRAM, &LIBRARY, &HANDLERS, false, BuildMode::Development);
    let (last, counters) = (REQUESTS, REQUESTS * 2);
    let sum = REQUESTS * (REQUESTS + 1) / 2;
    let expected = format!("{} {sum} {last} {last} {last} {counters} {REQUESTS} {}", REQUESTS * 5, sum * 2);
    let (told, handlers) = HANDLERS.split_last().expect("a handler");
    assert_eq!(answer(program, BuildMode::Development, handlers, REQUESTS, told), expected);
}
