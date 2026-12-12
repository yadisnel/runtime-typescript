function firstOf<T>(items: T[]): T {
  return items[0];
}
const pair: [number, string] = [1, "a"];
const either: number | string = firstOf(pair);
const wrongPick: boolean = firstOf(pair);
function orDefault<T>(value: T | undefined, fallback: T): T {
  return value ?? fallback;
}
const maybe: string | undefined = undefined;
const chosen: number = orDefault(maybe, "x");
function valueOf<T>(box: { value: T }): T {
  return box.value;
}
const unboxed: string = valueOf({ value: 1 });
function both<T>(a: T, b: T): T {
  return a ?? b;
}
const mixed: boolean = both(1, "two");
function apply<T>(fn: ({ n }: { n: T }) => void, arg: T): void {
  fn({ n: arg });
}
apply(({ n }) => n, 3);
function tooMany<A, B>(a: A): A {
  return a;
}
tooMany<number>(1);
function describe(v: string | number | bigint | undefined | (() => void) | { k: number }): string {
  if (typeof v === "bigint") {
    const big: bigint = v;
    return String(big);
  }
  if (typeof v === "undefined") {
    const none: undefined = v;
    return String(none);
  }
  if (typeof v === "function") {
    const call: () => void = v;
    return String(call);
  }
  if (typeof v === "object") {
    const obj: { k: number } = v;
    return String(obj);
  }
  return String(v);
}
function lists(v: number[] | string): number {
  if (Array.isArray(v)) {
    const list: number[] = v;
    return list.length;
  }
  const text: string = v;
  return text.length;
}
function truthy(v: 0 | 1 | "" | "a" | null): string {
  if (v) {
    const set: 1 | "a" = v;
    return String(set);
  }
  const unset: 0 | "" | null = v;
  return String(unset);
}
function nullish(v: string | null | undefined): string {
  if (v == null) {
    const nothing: null | undefined = v;
    return String(nothing);
  }
  return v;
}
function loops(values: number[]): number {
  let total: number | undefined;
  for (const value of values) {
    total = value;
  }
  let seq: number | undefined;
  (seq = 1), (seq = 2);
  let checked: number | undefined;
  checked = 3 satisfies number;
  for (let [a] = [1]; a < 2; a++) {
    total = a;
  }
  return (total ?? 0) + seq + checked;
}
export { either, wrongPick, chosen, unboxed, mixed, describe, lists, truthy, nullish, loops };
