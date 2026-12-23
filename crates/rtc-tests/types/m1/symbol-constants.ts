// @filename: one.ts
export const KEY: unique symbol = Symbol("one");
export interface HasOne {
  [KEY]: number;
}
// @filename: other.ts
export const KEY: unique symbol = Symbol("other");
export interface HasOther {
  [KEY]: string;
}
// @filename: main.ts
import { type HasOne, KEY } from "./one";
import { type HasOther, KEY as OTHER } from "./other";

export const both: HasOne & HasOther = { [KEY]: 1, [OTHER]: "x" };
export const n: number = both[KEY];
export const s: string = both[OTHER];
export const wrong: string = both[KEY];
export const swapped: HasOne = { [OTHER]: 1 };

export function f(value: string | symbol | { description?: string }): string | undefined {
  if (typeof value === "symbol") {
    const text: string = value.description;
    return value.toString() + text;
  }
  return typeof value === "string" ? value : value.description;
}
