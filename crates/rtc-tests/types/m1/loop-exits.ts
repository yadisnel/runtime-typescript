// What `break`, `continue`, `throw` and `return` leave of a name after loops and blocks.
declare const cond: boolean; declare function next(): string | undefined; declare function fail(): never;
type N = string | number | boolean | undefined;
export function a(x: N): void { while (true) { if (typeof x === "string") { break; } x = next(); } const n: null = x; void n; }
export function b(x: N): void { while (cond) { if (x === undefined) { return; } if (cond) { x = 1; continue; } x = "a"; } const n: null = x; void n; }
export function c(): void { let x: N; for (x = 1; cond; x = true) { const n: null = x; x = "a"; void n; } const n: null = x; void n; }
export function d(): void { let x: N = undefined; do { x = 1; if (cond) { x = "a"; continue; } if (cond) { x = true; break; } } while (typeof x === "string"); const n: null = x; void n; }
export function e(x: N): void { outer: for (const k of [1]) { for (const j of [2]) { if (cond) { x = 1; continue outer; } if (cond) { x = "a"; break outer; } void [k, j]; } x = true; } const n: null = x; void n; }
export function f(x: N): void { try { x = 1; next(); x = "a"; } catch { const n: null = x; x = true; void n; } const n: null = x; void n; }
export function g(x: N): void { try { x = 1; } finally { const n: null = x; void n; } const n: null = x; void n; }
export function j(x: N): void { lab: { if (cond) { x = 1; break lab; } x = "a"; } const n: null = x; void n; }
export function k(x: N): void { if (cond) { x = 1; } else { throw new Error("a"); } const n: null = x; void n; }
export function m(): number { let x: number; while (true) { if (cond) { x = 1; break; } } return x; }
export function n1(): number { let x: number; for (;;) { x = 1; if (cond) break; } return x; }
export function o(): number { let x: number; try { x = 1; } catch { return 2; } return x; }
export function q(): number { let x: number; switch (cond) { case true: x = 1; break; case false: x = 2; break; } return x; }
export function r(x: string | null): void { let line: string | null; while ((line = x) !== null) { const n: 0 = line; void n; } const n: 0 = line; void n; }
export function s(x: N): void { if (x === undefined) { x = "a"; } const n: 0 = x; void n; }
export function t(x: { v: N }): void { if (x.v === undefined) { return; } const n: 0 = x.v; if (cond) { x.v = 1; } const m: 0 = x.v; void [n, m]; }
export function u(x: unknown): void { if (typeof x === "string" || typeof x === "number") { const n: 0 = x; void n; } else { const n: 0 = x; void n; } const n: 0 = x; void n; }
export function v(x: N): void { { if (x === undefined) { return; } } const n: 0 = x; void n; }
export function w(x: N): void { for (const k of [1, 2]) { if (typeof x === "string") { continue; } const n: 0 = x; void [n, k]; } }
export function y(x: N): void { switch (typeof x) { case "string": case "number": break; default: return; } const n: 0 = x; void n; }
export function z(x: N): void { while (typeof x !== "string") { x = next(); } const n: 0 = x; void n; }
