// @filename: main.ts
import own, { held, n, s as text, shape } from "./held.ts";

function read(): string[] {
  const all: string[] = [];
  if (n !== undefined) {
    all.push(n.toFixed(1));
  }
  all.push(text === null ? "none" : text.toUpperCase());
  if (held) {
    all.push(held.toUpperCase());
  }
  if (shape.kind === "a") {
    all.push(String(shape.size));
  }
  if (own !== undefined) {
    all.push(own("own"));
  }
  if (typeof n === "number") {
    const more: number = n + 1;
    all.push(String(more));
  }
  return all;
}

export function run(): string {
  return read().join(" ");
}
// @filename: held.ts
export const n: number | undefined = [1, 2].length > 1 ? 1.25 : undefined;
export const s: string | null = [1, 2].length > 1 ? "text" : null;
export let held: string | undefined = "held";
export type Shape = { kind: "a"; size: number } | { kind: "b"; name: string };
export const shape: Shape = [1].length > 0 ? { kind: "a", size: 3 } : { kind: "b", name: "x" };
const own: ((text: string) => string) | undefined = [1].length > 0 ? (text) => text + "!" : undefined;
export default own;
