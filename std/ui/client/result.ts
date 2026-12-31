// What `std/result/mod.ts` asks of the compiler, for the browser: `crates/rtc-client` gives it this file in place of
// `std/result/native.ts`. The types are gone there, so a value of another type is the same one.

export function textOf(value: unknown): string {
  return `${value}`;
}

export function retyped<T>(value: T): T {
  return value;
}

export function listOf<T>(values: readonly T[]): readonly T[] {
  return values;
}
