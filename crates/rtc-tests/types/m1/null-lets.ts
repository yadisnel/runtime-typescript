// @filename: main.ts
import { nil } from "./lets";
let first = null;
first = "a";
export const a: number = first;
let second = undefined;
second = 2;
export const b: string = second;
let kept = null;
export const c: string = kept;
export function reads(): string {
  return kept;
}
let changed = null;
export function later(): string {
  return changed;
}
changed = 1;
export function local(flag: boolean): string {
  let found = null;
  if (flag) {
    found = 1;
  }
  return found;
}
export function loops(items: string[]): number {
  let last = null;
  for (const item of items) {
    last = item;
  }
  return last;
}
let both = null, wrapped = (null);
both = 1;
wrapped = 1;
export const d: string = both;
export const e: string = wrapped;
let voided = void 0;
voided = 1;
let asserted = null as null;
asserted = 1;
export let shown = null;
shown = 1;
let { inside } = { inside: null };
inside = 1;
const fixed = null;
export const f: string = fixed;
export const g: string = nil;
export function early(): string {
  return below;
}
let below = null;
below = "b";
export const h = (): string => below;
let grown = null;
grown = { n: 1 };
grown.n = "2";
export const i: string = grown.n;
// @filename: lets.ts
let nil = null;
nil = "a";
export { nil };
