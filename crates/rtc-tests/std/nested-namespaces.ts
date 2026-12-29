// Modules that export others as objects, at any depth: `outer.middle.deep.twice`.
// @filename: deep.ts
export function twice(value: number): number {
  return value * 2;
}
export const base = 7;
export class Counter {
  static made = 0;
  constructor(readonly start: number) {
    Counter.made += 1;
  }
}
// @filename: other.ts
export function twice(value: number): string {
  return `${value}${value}`;
}
// @filename: middle.ts
export * as other from "./other.ts";
export * as deep from "./deep.ts";
export * as again from "./other.ts";
export const name = "middle";
// @filename: outer.ts
export * as middle from "./middle.ts";
// @filename: main.ts
import * as outer from "./outer.ts";
import { middle } from "./outer.ts";
import { deep } from "./middle.ts";

export function run(): string {
  const counter = new outer.middle.deep.Counter(3);
  const twice = middle.deep.twice;
  return [
    deep.twice(4),
    middle.deep.twice(5),
    outer.middle.deep.twice(6),
    twice(7),
    middle.other.twice(8),
    outer.middle.again.twice(9),
    [1, 2].map(outer.middle.deep.twice).join("+"),
    middle.deep.base,
    outer.middle.name,
    counter.start,
    middle.deep.Counter.made,
  ].join(" ");
}
