// What a parameter's own default does not say, the defaults of its pattern do.
export function point({ x, y = 0 } = { x: 0 }) {
  return x + y;
}
point();
point({ x: 1 });
point({ x: 1, y: 2 });
point({ x: 1, y: "a" });
export function pair([first, second = 0] = [0]) {
  return first + second;
}
pair([1]);
pair([1, 2]);
pair([1, "a"]);
export function made({ list = [1], name } = { name: "a" }) {
  return [list, name];
}
made({ name: "b" });

type Link = { href: string; on?: (event: string) => void } | { href?: never; on?: (event: number) => void };
const part = Math.random();
export const link: Link = { href: `a${part}`, on: (event) => event.length };
export const none: Link = { on: (event) => event.toFixed() };

export function later(ask = (function* () { yield last; })(), last = 1) {}
export function awaited(ask = (async () => last)(), last = 1) {}
export function now(ask = (() => last)(), last = 1) {}

// In a pattern with a type, a default that may be `undefined` leaves it in the type of the name.
type Size = { width?: number; height?: number; depth: number };
export function height({ width, height = width }: Size): number { return height; }
export function sure({ width = 1, height = width }: Size): number { return height; }
export function depth({ width, depth = width }: Size): number { return depth; }
export function text({ width = "a" }: Size): number { return width; }
export function last({ width, sizes: [size = width] }: { width?: number; sizes: [number?] }): number { return size; }
