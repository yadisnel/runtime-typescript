// What inference finds for the infer of a conditional type, and backwards through a mapped one.
type UI<U> = (U extends unknown ? (k: U) => void : never) extends (k: infer I) => void ? I : never;
const a: null = {} as UI<{ a: 1 } | { b: 2 }>;
type RO<T> = { readonly [K in keyof T]: RO<T[K]> };
declare function ro<T>(x: T): RO<T>;
const b: null = ro({ a: { b: 1 }, c: [1, "x"] });
type DP<T> = { [K in keyof T]?: DP<T[K]> };
declare function dp<T>(x: T, y: DP<T>): void;
dp({ a: { b: 1 } }, { a: { b: "x" } });
type Un<T> = { [K in keyof T]: T[K] extends Box<infer V> ? V : T[K] };
type Box<T> = { v: T };
declare function un<T>(x: { [K in keyof T]: Box<T[K]> }): T;
const c: null = un({ a: { v: 1 }, b: { v: "s" } });
type G<T> = { [K in keyof T as `get${Capitalize<K & string>}`]: () => T[K] };
declare function g<T>(x: T): G<T>;
const d: null = g({ a: 1, bc: "x" });
function h<T extends { a: number }>(x: T, p: Partial<T>, m: { [K in keyof T]?: T[K] }) {
  m = x;
  m = p;
  p = m;
  m = {};
  x = m;
}
type Par<F> = F extends (...a: infer A) => infer R ? [A, R] : never;
const e: null = {} as Par<(x: number, y?: string) => boolean>;
declare function k<const T>(x: T): T;
const f: null = k({ a: [1, 2], b: { c: "x" } });
const i: null = k([1, (x: number) => x]);
