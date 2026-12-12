// @filename: mixed.ts
const value = 1;
export const other = 2;
export = value;
// @filename: main.ts
function pick(x: string): string;
function pick(x: number): boolean;
function pick(x: string | number): string {
  return String(x);
}
let i: number;
for (i = 0; i < 3; i++) {}
function risky(): number {
  let result: number;
  try {
    return 1;
  } catch {
    result = 2;
  }
  return result;
}
for (const n of 5) {
}
const holder = { item: 0 };
for (holder.item of [1, 2]) {
}
const lists: number[] | string[] = [1];
for (const element of lists) {
  const narrow: boolean = element;
}
const [first, second]: [number, string] = [1, 2];
const { size }: { size: number } = { size: "big" };
function greet(name: string = 1, count = 2): number {
  return count;
}
async function late(): Promise<number> {
  return "soon";
}
outer: for (const a of [1]) {
  try {
    break outer;
  } finally {
  }
}
function unpack({ a }: { a: number } = { a: "x" }): string {
  return a;
}
function first2([b]: [number] = ["y"]): number {
  return b;
}
const pickD = ({ d }: { d: string }): number => d;
export default interface Shape {
  area: number;
}
export { pick, risky, first, second, size, greet, late, unpack, first2, pickD };
