let a: string | null = null;
const b: string | null = null;
let never: string | number = "a";
export function declared(): number {
  return (a === null ? 0 : a.length) + (b === null ? 0 : b.length) + (typeof never === "string" ? 0 : never);
}
class C {
  m(): number { return b === null ? 0 : b.length; }
  get g(): number { return a === null ? 0 : a.length; }
  f = (): number => (b === null ? 0 : b.length);
  static s = b === null ? 0 : b.length;
  constructor() { if (b !== null) b.length; }
}
export const arrow = (): number => (b === null ? 0 : b.length);
export const inFn = function (): number { return a === null ? 0 : a.length; };
export const obj = { m(): number { return b === null ? 0 : b.length; }, get g(): number { return b === null ? 0 : b.length; } };
export const K = class { m(): number { return b === null ? 0 : b.length; } };
function nested(p: string | null): void {
  if (p === null) return;
  function inner(): number { return p.length; }
  const arrowInDecl = () => { function deep(): number { return p.length; } return deep() + p.length; };
  inner(); arrowInDecl();
}
export { C, nested };
export function set(): void { a = "x"; }
export let shared: string | null = null;
export const readsShared = (): number => (shared === null ? 0 : shared.length);
let later: string | null = null;
export const testsInside = (): number => {
  if (later === null) return 0;
  const again = (): number => later.length;
  return later.length + again();
};
later = "x";
export function runsHere(p: string | number): number {
  if (typeof p === "number") return p;
  return (function () { return p.length; })() + (() => p.length)();
}
export function kept(p: string | number, q: string | number): number {
  if (typeof p === "number" || typeof q === "number") return 0;
  const byArrow = (): number => p.length + q.length;
  const byLiteral = { m(): number { return p.length; }, get g(): number { return p.length; }, set s(v: number) { p.length; } };
  const byClass = class { m(): number { return p.length; } get g(): number { return p.length; } f = p.length; static s = p.length; constructor() { p.length; } };
  class Declared { m(): number { return p.length; } f = p.length; static s = p.length; }
  q = 1;
  return byArrow() + byLiteral.m() + new byClass().m() + new Declared().m();
}
