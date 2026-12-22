// The primitives an object type takes, by the tag typeof gives, and an optional chain on a type parameter that may be
// undefined.
function a(x: { toString(): string } | undefined) { return typeof x === "string" ? x.toUpperCase() : ""; }
function c(x: { toString(): string }) { if (typeof x === "number") return x.toFixed(); const s: string = x; return s; }
function d(x: { foo: string }) { if (typeof x === "string") { const y: never = x; return y; } return x.foo; }
function e(x: { length: number } | number) { if (typeof x === "string") { const y: boolean = x; return y; } return x; }
function f<T extends { x: string } | undefined>(obj: T) {
  if (obj?.x === "hello") { obj; const s: string = obj; return s; }
  if (obj?.x) { return obj.x; }
  if (typeof obj?.x === "string") { return obj.x.length; }
  const v = obj?.x; const w: number = v; return w;
}
function g<T extends { x: string }>(obj: T | undefined) { const v: number = obj?.x; if (obj) return obj.x; return v; }
