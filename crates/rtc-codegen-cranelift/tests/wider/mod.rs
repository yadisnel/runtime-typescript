//! A call of a method that gives a promise, on an object whose field got, through an alias of a wider type, an instance of a
//! class whose method of that name gives none.

use rtc_codegen_common::backend::BuildMode;

use crate::requests::{answer, compiled};

const PROGRAM: &str = r#"
interface Box { n: number }
interface Source { next(): Promise<Box> }
interface Holder { source: Source }

let ran = 0;
const answers: string[] = [];

class Waits {
  next(): Promise<Box> {
    return Promise.resolve({ n: 1 });
  }
}

class Now {
  extra = 7;
  next(): Box {
    ran += 1;
    return { n: this.extra };
  }
}

function widen(of: { source: Source | Now }, source: Now): void {
  of.source = source;
}

function step(of: Holder): string {
  try {
    void of.source.next();
    return "gives";
  } catch (error) {
    return error instanceof TypeError ? "throws" : "another";
  }
}

export function request(): void {
  const own: Holder = { source: new Waits() };
  const wide: Holder = { source: new Waits() };
  widen(wide, new Now());
  answers.push(step(own), step(wide));
}

export function told(): string {
  return `${ran} ${answers.join(" ")}`;
}
"#;

/// What the calls of the program do in a build of `mode`.
pub fn calls(mode: BuildMode) -> String {
    answer(compiled(PROGRAM, &[], &["request", "told"], false, mode), mode, &["request"], 1, "told")
}
