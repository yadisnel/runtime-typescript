// @filename: lib/values.ts
export const shared = 1;
// @filename: main.ts
import { shared } from "/lib/values";
type Literal = { ["a"]: number };
interface Keyed {
  ["a" + "b"]: number;
}
const abcdefgh = 1;
const far: number = a;
function untypedDecorator(target, context) {}
class Decorated {
  @untypedDecorator untyped = 1;
}
enum Empty {}
enum Negative {
  Low = -1,
  High = 1,
}
const low: Negative.High = Negative.Low;
declare const count: number;
const satisfied = count satisfies string;
const sure: string = count!;
let total = 0;
total += missingValue;
type Deep = { a: { b: { c: { d: { e: { f: { g: { h: { i: { j: { k: { l: number } } } } } } } } } } } };
declare const deep: Deep;
const deepText: string = deep;
function collect(...values: number[]): number {
  return values.length;
}
const fromSpread = collect(...[1, 2]);
function pair(first: number, second: string): number {
  return first;
}
const fromPairs = pair(...[1, 2]);
type Distribute<T> = T[] extends string[] ? "yes" : "no";
const distributed: Distribute<string> = "no";
type Checked = Missing extends string ? 1 : 2;
type ReadMissing = Readonly<Missing>;
export { shared, far, Decorated, Empty, low, satisfied, sure, total, deepText, fromSpread, fromPairs, distributed };
export type { Literal, Keyed, Checked, ReadMissing };
