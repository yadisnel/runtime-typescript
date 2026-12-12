function len(s: string | undefined): number {
  if (s === undefined) {
    return 0;
  }
  return s.length;
}
function pick(v: string | number): string {
  if (typeof v === "string") {
    return v.toUpperCase();
  }
  return v.toFixed(2);
}
function first(xs: number[]): number {
  const x = xs[0];
  if (x !== undefined) {
    return x + 1;
  }
  return 0;
}
function truthy(s: string | undefined): string {
  return s ? s.trim() : "";
}
function early(n: number | undefined): number {
  if (!n) {
    return 0;
  }
  return n * 2;
}
function both(a: string | undefined, b: number | undefined): number {
  if (a !== undefined && b !== undefined) {
    return a.length + b;
  }
  return 0;
}
function loop(s: string | undefined): number {
  let total = 0;
  while (s !== undefined) {
    total += s.length;
    s = undefined;
  }
  return total;
}
function wrong(v: string | number): string {
  if (typeof v === "number") {
    return v.toUpperCase();
  }
  return v.charAt(0) + v.length;
}
function unchecked(s: string | undefined): number {
  return s.length;
}
export { len, pick, first, truthy, early, both, loop, wrong, unchecked };
