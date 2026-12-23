// An array, a tuple or a string where an iterable of other elements is asked.
declare const numbers: number[];
declare const fixed: readonly [number, string];
const a: Iterable<string> = numbers;
const b: Iterable<string> = [1, 2];
const c: Iterable<string, unknown> = numbers;
const d: Iterable<string> = fixed;
const e: Iterable<number> = "text";
const f: Iterable<number | string> = fixed;
const g: Iterable<string> = "text";
const h: { [Symbol.iterator](): Iterator<number> } = numbers;
const i: { [Symbol.iterator](): Iterator<string> } = numbers;
declare function take(list: Iterable<string>): string;
take(numbers);
take([1]);
take(["one"]);
new Set<string>(numbers);
new Map<string, number>([[1, 2]]);
