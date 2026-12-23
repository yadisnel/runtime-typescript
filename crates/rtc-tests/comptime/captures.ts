// What a closure may use of the code around it.
const LIMIT = 3;
let count = 0;
count += 1;

const base = comptime(() => LIMIT);
export const doubled = comptime(() => base * 2);
export const mutable = comptime(() => count); // @error: capture `count`

export function local(size: number): number {
  const known = comptime(() => 1);
  const other = 2;
  const fromKnown = comptime(() => known + 1);
  const fromParameter = comptime(() => size); // @error: capture `size`
  const fromLocal = comptime(() => { const own = 1; return own + other; }); // @error: capture `other`
  return known + other + fromKnown + fromParameter + fromLocal;
}

function build(): number { return LIMIT; }
export const named = comptime(build);
export function given(f: () => number): number {
  return comptime(f); // @error: capture ``
}

class Size {
  width = 2;
  double(): number {
    return comptime(() => this.width * 2); // @error: capture `this`
  }
  inner(): number {
    return comptime(() => [1].map((n) => n * this.width).length); // @error: capture `this`
  }
  own(): number {
    return comptime(() => new Size().width);
  }
}
export const sizes = [new Size().double(), new Size().inner(), new Size().own()];
