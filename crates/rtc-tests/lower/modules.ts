// @filename: base.ts
export const base = 40;
export let count = 0;
export function bump(by: number): number {
  count += by;
  return count;
}
// @filename: main.ts
import { base, bump, count as current } from "./base";

const total = base + 2;
let log = "start";

function note(text: string): void {
  log += "," + text;
}

note("a" + total);
bump(3);

export function run(): string {
  bump(4);
  const f = bump;
  f(10);
  return `${log} ${current}`;
}
