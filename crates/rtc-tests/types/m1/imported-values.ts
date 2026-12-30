// @filename: main.ts
import { held, n, shape } from "./held";
if (n !== undefined) {
  const size: number = n;
  // A function that runs later does not know it: another module may have given it another value.
  const later = (): number => n;
}
const early: number = n;
const text: string = held ? held : "";
const size: number = shape.kind === "a" ? shape.size : shape.size;
if (typeof n === "number" && n > 1) {
  const one: string = n;
}
export const all = [early, text, size];
// @filename: held.ts
export const n: number | undefined = Math.random() > 1 ? 1 : undefined;
export let held: string | undefined = "held";
export function drop(): void {
  held = undefined;
}
export type Shape = { kind: "a"; size: number } | { kind: "b"; name: string };
export const shape: Shape = Math.random() > 1 ? { kind: "a", size: 3 } : { kind: "b", name: "x" };
