// `typeof a.b` reads what the conditions around it know, and an object that may not be there is an error.
interface D { a?: { b?: { c?: string } }; n: { x: number } | null; m: { x: number } | null | undefined }
export function f(d: D, e: D | undefined): void {
  type A0 = typeof d.a.b; type N = typeof d.n.x; type M = typeof d.m.x; type E = typeof e.a;
  if (d.a) { type B = typeof d.a.b; type C = typeof d.a.b.c; const b: B = 1; const c: C = 1; void [b, c]; for (const z of [1]) { type Q = typeof d.a.b.c; if (d.a.b) { type W = typeof d.a.b; const w: W = 1; type V = typeof d.a.b.c; void w; } void z; } }
}
