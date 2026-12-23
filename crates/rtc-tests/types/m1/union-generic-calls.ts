// A union of functions with type parameters is called as one: those with the same ones, or one with some and others
// with none.
class Full<T> {
  readonly full = true;
  constructor(readonly value: T) {}
  map<U>(f: (v: T) => U): Full<U> | Empty<never> { return new Full(f(this.value)); }
  or(_other: T): T { return this.value; }
  else(_f: (e: never) => T): T { return this.value; }
  fold<U>(arms: { full: (v: T) => U; empty: (e: never) => U }): U { return arms.full(this.value); }
  keep<U extends string>(value: U): U { return value; }
}
class Empty<E> {
  readonly full = false;
  constructor(readonly error: E) {}
  map<U>(_f: (v: never) => U): Full<U> | Empty<E> { return this; }
  or<T>(other: T): T { return other; }
  else<T>(f: (e: E) => T): T { return f(this.error); }
  fold<U>(arms: { full: (v: never) => U; empty: (e: E) => U }): U { return arms.empty(this.error); }
  keep<U extends number>(value: U): U { return value; }
}
declare const box: Full<number> | Empty<string>;
export const mapped: Full<string> | Empty<string> = box.map((v) => v.toFixed(1));
export const other = box.or(3);
export const wrongOther = box.or("x");
export const called: number = box.else((e) => e.length);
export const folded: boolean = box.fold({ full: (v) => v > 1, empty: (e) => e === "" });
export const wrongFold: string = box.fold({ full: (v) => v > 1, empty: (e) => e === "" });
export const kept = box.keep("a");
export const written = box.map<string>((v) => String(v));
declare const pair: (<T>(a: T) => T[]) | (<S>(a: S) => S);
export const both: number = pair(1);
declare const lengths: (<T>(a: T) => T) | (<T, U>(a: T, b: U) => U);
export const neither = lengths(1, 2);
