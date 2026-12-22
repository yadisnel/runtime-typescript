// Object literals that end up in one type take the properties of the others as absent ones.
declare const c: boolean;
const z = c ? { a: 1 } : { b: 2 };
const z1: string = z.a;
const l = [{ a: 1 }, { b: "x" }];
const l1: boolean = l[0].b;
const j = { q: c ? { a: 1 } : { b: 2 } };
const j1: string = j.q.a;
const o1 = { a: 1 }; const o2 = { b: 2 };
const k = c ? o1 : o2; k.a;
const m = c ? o1 : { b: 2 }; m.a;
const n = c ? { a: 1 } : { b: 2 } as const; n.a;
const p = c ? { a: 1 } : { a: "x", b: 2 }; p.b;
let q = [{ a: 1 }, o2]; q[0]?.a;
const r = c ? { a: 1 } : { b() { return 1; } }; r.b?.();
function l2(o: { c?: string; w?: number } | undefined) { const { c, w } = o || {}; const p: boolean = c; return [p, w]; }
const h: string = (c ? { a: 1 } : { b: 2 }).a;
