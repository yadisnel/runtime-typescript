declare function fail(): never; declare const o: { fail(): never; n: { f(m: string): never } }; const inferred = () => { throw new Error("a"); }; const typed: () => never = inferred; const arrow = (): never => fail();
type N = string | number | undefined;
export function a(x: N): number { if (typeof x === "number") { return x; } fail(); }
export function b(x: N): number { if (typeof x === "number") { return x; } o.fail(); }
export function c(x: N): number { if (typeof x === "number") { return x; } o.n.f("a"); }
export function d(x: N): number { if (typeof x === "number") { return x; } inferred(); }
export function e(x: N): number { if (typeof x === "number") { return x; } typed(); }
export function f(x: N): number { if (typeof x === "number") { return x; } arrow(); }
export function g(x: N): void { if (x === undefined) { fail(); } const n: null = x; void n; }
export function h(x: N): void { if (x === undefined) { void fail(); } const n: null = x; void n; }
export function i(x: N, fail: () => never): void { if (x === undefined) { fail(); } const n: null = x; void n; }
export function j(x: N): void { try { x = 1; fail(); } catch { const n: null = x; void n; } const n: null = x; void n; }
export function k(): number { let x: number; if (o) { x = 1; } else { fail(); } return x; }
export class C { stop(): never { throw new Error("a"); } m(x: N): void { if (x === undefined) { this.stop(); } const n: null = x; void n; } static s(): never { throw new Error("a"); } }
export function l(x: N): void { if (x === undefined) { C.s(); } const n: null = x; void n; }
export function m(x: N): number { if (x === undefined) { return fail(); } const n: null = x; void n; return 1; }
function plain() { return fail(); } export function p(x: N): void { if (x === undefined) { plain(); } const n: null = x; void n; }
export function q(x: N, c?: { f(): never }): void { if (x === undefined) { c?.f(); } const n: null = x; void n; }
