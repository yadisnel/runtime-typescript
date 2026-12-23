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
