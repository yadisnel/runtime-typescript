// @filename: overloaded.ts
export default function choose(value: number): number;
export default function choose(value: string): string;
export default function choose(value: number | string): number | string {
  return value;
}
// @filename: main.ts
import choose from "./overloaded";
const chosen: boolean = choose(1);
enum Signs {
  Plus = +1,
  Flip = ~1,
}
const sign: string = Signs.Plus;
declare const deep: { a: { b: { c: { d: { e: { f: { g: { h: { i: { j: { k: number } } } } } } } } } } };
const deepText: string = deep;
declare const either: Promise<number> | Promise<string>;
async function waits(): Promise<boolean> {
  return await either;
}
function* numbers(): Generator<number, void, unknown> {
  yield;
  yield* [1, 2];
}
function collect(...values: number[]): number {
  return values.length;
}
declare const more: number[];
const nested = collect(...[...more]);
const fits = collect(...more);
const wrong = collect(...["a"]);
function letters(value: "a" | "b" | "c"): number {
  switch (value) {
    case "a":
    case "b":
      return 1;
    case "c":
      return 2;
  }
}
function falls(value: "a" | "b"): number {
  switch (value) {
    case "a":
      return 1;
    case "b":
  }
}
export { chosen, sign, deepText, waits, numbers, nested, fits, wrong, letters, falls };
