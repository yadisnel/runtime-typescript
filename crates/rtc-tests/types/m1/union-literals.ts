interface A { a: number; b: string; }
interface B { a: string; c: number; d: number }
interface C { x: number }
const one: A | B = { a: 1, b: 2 };
const two: A | B = { a: 1, c: 2 };
const three: A | C = { a: "x", b: "y" };
const four: A | C = { a: 1 };
const five: A | B = { a: 1, b: "x", e: 1 };
const six: A | B = { a: true, c: 1, d: 2 };
function f(p: A | B): void {}
f({ a: 1, b: 2 });
f({ a: 1 });
f({ a: true, b: 2 });
const seven: (A | B)[] = [{ a: 1, b: 2 }];
function g(x: unknown, y: string | number[] | { z: number }, z: string | number) {
  if (x instanceof Object) { "a" in x; } else { x; }
  if (y instanceof Object) { const s: string = y; } else { const s: number = y; }
  if (z instanceof Object) { const n: string = z; }
}
let n = 10n;
n **= 2n; n += 1n; n *= 2;
let big: number = 1n + 2n;
export {};
