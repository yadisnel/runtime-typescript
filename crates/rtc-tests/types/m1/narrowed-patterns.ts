// A pattern reads the properties of a place with the types conditions and assignments left them.
type T = { a: number | null; n: { b: string | null; c: { d?: number } }; k: "x" | "y" };
declare const t: T; declare let u: T;
if (t.a && t.n.b && t.n.c.d) {
  const { a, n: { b, c: { d } } } = t; const x: null = a; const y: null = b; const z: null = d;
  const { b: e, c } = t.n; const w: null = e;
  const { a: g = 1 } = (t); const v: null = g;
  let { a: h } = t; h = null;
  const f = () => { const { a: i } = t; const j: null = i; };
  const l = ({ a: m }: T) => m; const o: null = l(t);
}
u.a = 1; const { a: p } = u; const q: null = p; u = t; const { a: r } = u; const s: null = r;
class K { v: string | null = null; f() { if (!this.v) { return; } const { v } = this; const x: null = v; } }
if (t.k === "x") { const { k } = t; const x: null = k; const { ...rest } = t; const y: null = rest.k; }
function h2(t: { a?: { b?: string } }) { if (t.a?.b) { const { b } = t.a; const x: null = b; const { a: { b: c } } = t; const y: null = c; } }
function assigned(obj: { a?: number; b?: string }) {
  if (obj.a && obj.b) { let { a, b } = obj; ({ a, b } = obj); return [a, b]; }
  let c = 1; ({ a: c } = obj); return [c];
}
export { assigned };
