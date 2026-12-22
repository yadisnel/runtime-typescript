// @filename: a.ts
import { b } from "./b";
export const a = "a" + b;
export function name(): string {
  return "name";
}
// @filename: b.ts
import { a, name } from "./a";
export const b = "b" + name();
export function readsA(): string {
  return a;
}
// @filename: main.ts
import { a } from "./a";
import { readsA } from "./b";
export function run(): string {
  return a + readsA();
}
