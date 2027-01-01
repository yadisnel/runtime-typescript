//! A request that calls a function which another one returned, and leaves in the module what it gives: the variables that
//! such a function holds outlive the arena of the request.

mod requests;

use requests::{answer, compiled};
use rtc_codegen_common::backend::BuildMode;

const REQUESTS: usize = 200;

const PROGRAM: &str = r"
interface Box { n: number }

let asked = 0;
const kept: Box[] = [];

function constant(n: number): () => Box {
  const held = { n };
  return () => held;
}

function variable(n: number): [set: (box: Box) => void, get: () => Box] {
  let held: Box = { n };
  return [(box) => {
    held = box;
  }, () => held];
}

export function constants(): void {
  asked += 1;
  kept.push(constant(asked)());
}

export function variables(): void {
  asked += 1;
  const [set, get] = variable(asked);
  kept.push(get());
  set({ n: 0 });
}

export function told(): string {
  return `${kept.length} ${kept.reduce((sum, box) => sum + box.n, 0)} ${kept.at(-1)?.n ?? 0}`;
}
";

const HANDLERS: [&str; 3] = ["constants", "variables", "told"];

#[test]
fn what_a_returned_function_holds_outlives_the_request() {
    let program = compiled(PROGRAM, &[], &HANDLERS, false, BuildMode::Development);
    let boxes = REQUESTS * 2;
    let expected = format!("{boxes} {} {boxes}", boxes * (boxes + 1) / 2);
    assert_eq!(answer(program, BuildMode::Development, &HANDLERS[..2], REQUESTS, HANDLERS[2]), expected);
}
