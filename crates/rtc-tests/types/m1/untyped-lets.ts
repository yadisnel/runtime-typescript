// A variable without a type, in the test of a loop whose body adds to it, and in the functions made after its last
// assignment, where it keeps the type it was given.
function loop_a() { let x; while (x < 1) { x += 1; } }
function loop_b() { let x; while (x < 1) { x = 1 + x; } }
function loop_c() { let x; while (x < 1) { x = (x) + 1; } }
function loop_d() { let x; while (x < 1) { x = x + 1 + 2; } }
function loop_e() { let x; while (x < 1) { x = 1; x = x + 1; } }
function loop_f() { let x; while (x < 1) { x++; } }
function loop_i() { let x; while (x < 1) { x = x + 1; x = 2; } }
function loop_j() { let x; while (x.length < 1) { x = x + 1; } }
function loop_k() { for (let x; x < 1; x = x + 1) { } }
function loop_m() { let x; while (x) { x = x + 1; } }
function kept_a(c: boolean) { let x; if (c) { x = 1; } else { x = 2; } return () => x; }
function kept_b(c: boolean) { let x; if (c) { x = 1; } else { x = "a"; } return () => { const y: string = x; }; }
function kept_c() { let x; x = 1; const s = () => { x = 2; }; return () => x; }
function kept_d() { let x; try { x = 1; } catch { x = 2; } return () => x; }
function kept_e() { let x: string | undefined; x = "a"; while (x) { x = "b"; [1].map(() => x.length); } }
function kept_f() { let x: string | undefined; x = "a"; [1].map(() => x.length); }
function kept_g(p: string | undefined) { if (!p) p = "a"; [1].map(() => p.length); }
function kept_h(p: string | undefined) { while (!p) { p = "a"; [1].map(() => p.length); } }
function kept_i() { let x: string | undefined = "a"; const s = () => { x = undefined; }; if (x) { [1].map(() => x.length); } return s; }
function kept_j() { let x; x = 1; return function () { return x; }; }
function kept_k() { let x; x = 1; class K { m() { return x; } f = x; } return K; }
function kept_l() { let x; x = undefined; return () => x; }
function kept_m() { let x; x = 1; return () => () => x; }
function kept_n() { let x: number | undefined; x = 1; class K { m(): number { return x; } } return K; }
let top; top = 1; export const t = () => top;
export let shown; shown = 1; export const u = () => shown;
function kept_o() { let x; x = 1; const s = () => { let x; x = "a"; return x; }; const t = () => { const y: string = x; return y; }; return [s, t]; }
function kept_p(c: boolean) { let x; if (c) { x = 1; } return () => x; }
function kept_q() { let x; x = undefined; return () => { const y: null = x; return y; }; }
function kept_r(c: boolean) { let x; if (c) { x = 1; } else { x = undefined; } return () => { const y: null = x; return y; }; }
