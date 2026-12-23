// What fits a mapped type that waits, and what a value may be asserted to be.
type Loose<D> = { readonly [K in keyof D | "base"]?: string[] };
function lo<D>(): Loose<D> { return { base: ["x"] }; }
function lo2<D>(): Loose<D> { return { base: [1] }; }
function lo3<D>(): Loose<D> { return { other: ["x"] }; }
function lo4<D>(): { [K in keyof D | "base"]: string[] } { return { base: ["x"] }; }
type MM<T> = { [P in keyof T]: T[keyof T] };
function foo<U>(arg: U): MM<U> { return arg; }
function foo2<U>(arg: U): { [P in keyof U]: U[P] | string } { return arg; }
function foo3<U>(arg: U): { [P in keyof U]: string } { return arg; }
type M<T> = { [K in keyof T]: [T[K], undefined] };
type S<T> = { [K in keyof T]: string };
function f<T extends readonly unknown[], U, V extends { a: number }>(q: { status: string }[], n: number, o: { a: number }, p: { b: number }, l: string[]) {
  const a = q as M<T>;
  const b = n as M<T>;
  const c = o as M<T>;
  const d = q as S<T>;
  const e = l as S<T>;
  const g = o as M<U>;
  const h = n as M<U>;
  const i = q as M<U>;
  const j = o as M<V>;
  const k = p as M<V>;
  const m = n as M<V>;
  const r = o as S<V>;
  const s = p as S<V>;
  const t = o as { [K in keyof V]: number };
  const u = o as { [K in keyof V]?: string };
  const v = {} as M<V>;
  const w = {} as M<T>;
  const x = [] as M<T>;
}
