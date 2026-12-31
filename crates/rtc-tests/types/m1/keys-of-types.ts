// The keys of a union, of what has none, and of any value.
type K<T> = keyof T;
const a: keyof unknown = "b";
const b: K<unknown> = "b";
const c: K<{ a: 1 } | { b: 1 }> = "a";
const d: K<{ a: 1; c: 2 } | { b: 1; c: 3 }> = "c";
const e: K<{ a: 1; c: 2 } | { b: 1; c: 3 }> = "a";
const f: K<never> = {};
const g: K<never> = "x";
const h: K<null> = "x";
const i: K<object> = "x";
const j: K<{ a: 1 } & { b: 1 }> = "c";
function over<T>(this: T, k: keyof T): void {}
over.call({ a: 1 }, "b");
function both<T extends { a: 1 } | { a: 2; b: 3 }>(v: T, k: keyof T): T[keyof T] {
  v.a;
  return v[k];
}
both({ a: 1 }, "a");
both({ a: 2, b: 3 }, "c");
over.call({ a: 1, b: 2 } as { a: 1 } | { b: 2 }, "a");
export {};
