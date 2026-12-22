// An assertion asks that one of the two types may hold a value of the other: a property may be missing where the other
// type needs it, and one member of a union is enough.
enum Phase { None = "", Time = "time" }
interface Skin { id: string }
interface Settings { skins: Skin[]; mode: { value: Phase } }
interface Foo { a: string; b: string; c?: string }
const s2 = { skins: [], mode: { value: "x" } } as Settings;
const f2 = { a: "x", c: 1 } as Foo;
const f3 = { z: "x" } as Foo;
function g<T, U extends { q: number }, V extends null | undefined>(key: string, v: T) {
  const a = {} as T;
  const b = {} as U;
  const c = {} as V;
  const d = key as keyof T;
  const e = true as keyof T;
  const f = v as string;
  const h = "x" as T;
  const i = { q: "a" } as U;
  const j = { r: 1 } as T;
  return [a, b, c, d, e, f, h, i, j];
}
class P { private x = 1; y = 2 }
const p2 = { x: 1, y: 1 } as P;
const l2 = ["a"] as number[];
declare const fn1: { (x: string): void; k: string };
const r3 = fn1 as { k: string; m: number };
