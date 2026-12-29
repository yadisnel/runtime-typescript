// @environment
// Options with a `length` that is an integer: no list is one of them, whose length is a `number`, nor an object whose
// length may not fit.
interface Options {
  readonly name?: string;
  readonly length?: i32;
}

interface Sized {
  readonly length: number;
}

function lengthOf(options: Options = {}): i32 {
  return options.length ?? 32;
}

function sizeOf(sized: Sized): number {
  return sized.length;
}

class Long {
  readonly length: i64 = 5;
}

export function run(): string {
  return [lengthOf(), lengthOf({ length: 40 }), lengthOf({ name: "x" }), sizeOf([1, 2, 3]), sizeOf({ length: 9 }), `${new Long().length}`]
    .join(" ");
}
