// @filename: shared/values.ts
export const one = 1;
export const two = 2;
export function pick(value: number): number;
export function pick(value: string): string;
export function pick(value: number | string): number | string {
  return value;
}
// @filename: shared/again.ts
export * from "./values";
export * from "./values";
export { one } from "./values";
export { two } from "./values";
export * from "./missing";
// @filename: shared/cycle-a.ts
export * from "./cycle-b";
export const fromA = "a";
// @filename: shared/cycle-b.ts
export * from "./cycle-a";
export const fromB = "b";
// @filename: shared/nested/deep.ts
import { one } from "../values";
export const deep: string = one;
// @filename: main.ts
import { one, two, pick } from "./shared/again";
import { fromA, fromB } from "./shared/cycle-a";
import * as values from "./shared/values";
const text: number = pick("x");
const sum: string = one + two;
const both: number = fromA + fromB;
const viaNamespace: string = values.one;
export { text, sum, both, viaNamespace };
