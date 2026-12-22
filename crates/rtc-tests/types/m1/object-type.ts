// `object` takes everything that is not a primitive value.
class P { x = 1; }
const a: object = new P();
const b: object = [1];
const c: object = () => 1;
const d: object = 1;
const e: object = "s";
const f: object = null;
const h: { x: number } = a;
const i: { x?: number } = a;
const j: P = a;
const s: string = a.toString();
function t(v: unknown, o: object | string, n?: object): number {
  if (typeof v === "object" && v !== null && "x" in v) { const q: string = v.x; const w: object = v; }
  if (typeof o === "string") { return o.length; }
  const bad: string = o;
  if (o instanceof P) { return o.x; }
  if ("k" in o) { const y: number = o.k; }
  const z: object = n;
  return 0;
}
const k: object[] = [new P(), {}, 1];
export { a, b, c, d, e, f, h, i, j, s, t, k };
