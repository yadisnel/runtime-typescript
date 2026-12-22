// A reference opened into its members infers as the reference does.
interface Th<Value> { then<V>(on: (value: Value) => V | Th<V>): Th<V>; }
declare function conv<R, I>(fn: (input: I) => R | Th<R>): (input: I) => Th<R>;
export function a1<Result>(r: Result): Th<Result> {
  return { then<V>(on: (value: Result) => V | Th<V>) { return conv<V, Result>(on)(r); } };
}
export function a2<Result>(r: Result): Th<Result> {
  return { then<V>(on: (value: Result) => V | Th<V>): Th<V> { return conv<V, Result>(on)(r); } };
}
export function a3<Result>(r: Th<Result>): Th<Result> {
  return { then<V>(on: (value: Result) => V | Th<V>) { return r.then(on); } };
}
export function a4<Result>(r: Result): Th<Result> {
  return { then(on) { return conv(on)(r); } };
}
interface Bx<Value> { map<V>(on: (value: Value) => V): Bx<V>; }
declare function mk<R, I>(fn: (input: I) => R): (input: I) => Bx<R>;
export function a5<Result>(r: Result): Bx<Result> {
  return { map<V>(on: (value: Result) => V) { return mk<V, Result>(on)(r); } };
}

// An alias that names itself is opened by `Array.isArray`.
export type E1 = L1 | "true" | "false";
export type L1 = ["and", ...E1[]] | ["not", E1];
export function b1(e: E1): void { if (Array.isArray(e)) { const s: number = e; } else { const t: number = e; } }
export function b2(e: E1): void { const s: number = e; }
export function b3(e: L1): void { const s: readonly unknown[] = e; }
export type E4 = L4 | "true" | "false";
export type L4 = ["and", E4];
export function b4(e: E4): void { if (Array.isArray(e)) { const s: number = e; } }
export type E5 = ["and", ...E5[]] | "true" | "false";
export function b5(e: E5): void { if (Array.isArray(e)) { const s: number = e; } }
