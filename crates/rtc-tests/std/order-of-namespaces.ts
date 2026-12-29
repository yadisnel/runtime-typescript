// A module that gives another one as a namespace runs after it, and before the one that imports the namespace.
// @filename: main.ts
import { values } from "./names.ts";

const got = values.first();

export function run(): string {
  return got;
}
// @filename: names.ts
export * as values from "./values.ts";
// @filename: values.ts
import { join } from "./texts.ts";

const FIRST = join("a", "value");

export function first(): string {
  return FIRST;
}
// @filename: texts.ts
const SPACE = [" "].join("");

export function join(left: string, right: string): string {
  return left + SPACE + right;
}
