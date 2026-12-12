declare const maybe: string | undefined;
declare const other: string;
declare function check(): boolean;
if (!maybe) {
  const none: undefined | "" = maybe;
}
if (check()) {
  const kept: string = other;
}
if (undefined !== maybe) {
  const set: string = maybe;
}
if (maybe === other) {
  const same: number = maybe;
}
declare const choice: "a" | "b" | null;
if (choice === "a") {
  const picked: "b" = choice;
}
if (choice == null) {
  const nothing: null = choice;
}
declare const kind: string;
declare const value: number | string;
if (typeof value === kind) {
  const anything: number | string = value;
}
declare const shape: { round: true; r: number } | { square: true; side: number };
const field = "round";
if (field in shape) {
  const either: number = 1;
}
if ("square" in shape) {
  const square: { square: true; side: number } = shape;
}
declare const list: number[] | string;
const Arrays = {
  isArray(candidate: unknown): boolean {
    return candidate !== undefined;
  },
};
if (Arrays.isArray(list)) {
  const listed: number[] | string = list;
}
declare let counter: number | undefined;
counter = 1;
while (check()) {
  for (counter = 0; counter < 1; counter++) {}
  let pair: number[] = [];
  let head: number | undefined;
  for ([head] of [pair]) {}
}
const total: number = counter;
type Box<T extends number, U = string> = { value: T; label: U };
const tooMany: Box<1, "a", true> = { value: 1, label: "a" };
const wrongBound: Box<string> = { value: "x", label: "y" };
const fine: Box<2> = { value: 2, label: "z" };
function collect<T>(...items: T[]): T {
  return items[0] ?? items[1];
}
const collected: string = collect(1, 2);
const helper = {
  wrap<T>(value: T): T[] {
    return [value];
  },
};
const wrapped: string[] = helper.wrap(3);
function literal<T extends string>(value: T): T {
  return value;
}
const exact: "x" = literal("y");
function pairOf<A, B>(value: A | B): [A, B] {
  return [value as A, value as B];
}
function fromTuple<T>(value: [T, T]): T {
  return value[0];
}
const fromNumber: string = fromTuple(5 as unknown as [number, number]);
function fromObject<T>(value: { inner: T }): T {
  return value.inner;
}
const missingInner: number = fromObject({ other: 1 } as unknown as { inner: string });
type Same<T> = T;
const readonlyText: Readonly<string> = 4;
type Keys<T> = { [K in "a" | "b"]: T };
const keyed: Keys<number> = { a: 1, b: "two" };
type Item<T> = T extends (infer U)[] ? U : T;
const item: Item<number[]> = "no";
type NotArray<T> = T[] extends string[] ? "strings" : "other";
const notArray: NotArray<number> = "strings";
type Checked<T> = T extends infer U extends string ? U : "none";
const checked: Checked<5> = "five";
type Unmatched<T> = T extends { never: infer N } ? N : "missing";
const unmatched: Unmatched<{ some: 1 }> = "found";
type Lookup<T, K extends keyof T> = T[K];
const looked: Lookup<{ a: number }, "a"> = "text";
export { tooMany, wrongBound, fine, collected, wrapped, exact, pairOf, fromNumber, missingInner, readonlyText, keyed };
export { item, notArray, checked, unmatched, looked, total };
export type { Same };
