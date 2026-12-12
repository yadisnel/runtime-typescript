// @filename: other.ts
export const shared = { size: 1 };
// @filename: main.ts
declare const text: string;
if (text === 5) {
}
declare const something: unknown;
if ("key" in something) {
}
function fromPair<T>(pair: [T, T]): T {
  return pair[0];
}
const fromArray: string = fromPair([1, 2] as number[]);
function fromBox<T>(box: { inner: T }): T {
  return box.inner;
}
const fromNumber: string = fromBox(5 as unknown as { inner: number });
function either<A, B>(value: A | B): A {
  return value as A;
}
const eitherValue: string = either<number, boolean>(1);
function orText<T>(value: T | string): T {
  return value as T;
}
const textOnly: number = orText("just text");
type Box<T> = { value: T; tag: "box" };
type Crate<T> = { value: T; tag: "box" };
function unbox<T>(box: Box<T>): T {
  return box.value;
}
declare const numberBox: Box<number>;
declare const stringCrate: Crate<string>;
const unboxed: string = unbox(numberBox);
const uncrated: number = unbox(stringCrate);
function pick<const T>(first: T, second: T): T {
  return first ?? second;
}
const picked: "a" = pick("a", "b");
type PartialMissing = Partial<Missing>;
type FunctionReadonly = Readonly<() => void>;
type PickedLength = Pick<string, "length">;
type ImportedShape = typeof import("./other");
type Indexed<K extends "a"> = { a: number }[K];
const indexed: Indexed<"a"> = "one";
type ArrayCheck<T> = T[] extends string[] ? "strings" : "others";
const arrayCheck: ArrayCheck<number> = "strings";
type FromMissing = Missing extends string ? 1 : 2;
type InferOther<T, U> = T extends { value: infer V extends U } ? V : never;
const inferred: InferOther<{ value: 5 }, number> = 6;
type Hole = `id-${Missing}`;
type Digit = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9;
type Many = `${Digit}${Digit}${Digit}${Digit}${Digit}${Digit}`;
const many: Many = 5;
type Computed = { ["a" + "b"]: number; [Symbol.iterator](): void };
type RestType = (...[first]) => void;
const Ab = 1;
const near: number = ab;
type Dup = { x: number; x: Missing };
export { fromArray, fromNumber, eitherValue, textOnly, unboxed, uncrated, picked, indexed, arrayCheck, inferred, many, near };
export type { PartialMissing, FunctionReadonly, PickedLength, ImportedShape, FromMissing, Hole, Computed, RestType, Dup };
