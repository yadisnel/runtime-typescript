// A name read where some path has not given it a value yet: after `try`, a loop and an `if`.
export function caught(f: () => number): number {
  let v: number;
  try { v = f(); } catch { console.log("failed"); }
  const q: null = v;
  return v;
}
let looped: string;
for (looped of ["a"]) { console.log(looped); }
const q: null = looped;
export function g(c: boolean): void { let v: number; if (c) { v = 1; } const q: null = v; void q; }
