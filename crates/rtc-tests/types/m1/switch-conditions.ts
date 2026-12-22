// What each clause of a `switch` leaves of a union, of `true` and of a `typeof`.
interface A { kind: "a"; a: string }
interface B { kind: "b"; b: string }
interface C { kind: "c"; c: string }
type U = A | B | C;
export function f1(u: U): string { if (u["kind"] === "a") { return u.a; } const n: number = u; return u["kind"]; }
export function f2(u: U): string { switch (u["kind"]) { case "a": return u.a; case "b": return u.b; default: return u.c; } }
export function f3(u: U): void { switch (true) { case u.kind === "a": { const n: number = u; void n; break; } case u.kind === "b": { const n: number = u; void n; break; } default: { const n: number = u; void n; } } }
export function f4(u: U): void { switch (true) { default: { const n: number = u; void n; break; } case u.kind === "a": case u.kind === "b": { const n: number = u; void n; break; } } }
export function f5<T extends U>(u: T): string { if (u.kind === "a") { const n: number = u; void n; return u.a; } const { kind, ...rest } = u; void [kind, rest]; return u.kind; }
export function f6<T extends U>(u: T): string { switch (u.kind) { case "a": return u.a; case "b": return u.b; default: { const n: number = u; void n; return u.c; } } }
export function f7(x: string | number | boolean): void { switch (typeof x) { case "string": { const n: null = x; void n; break; } case "number": case "boolean": { const n: null = x; void n; break; } default: { const n: null = x; void n; } } }
export function f8(x: string | number | boolean): void { switch (typeof x) { default: { const n: null = x; void n; break; } case "string": { const n: null = x; void n; break; } } }
export function f9(u: U): string { switch (u.kind) { case "a": default: { const n: number = u; void n; return ""; } case "b": return u.b; } }
export function g1(x: string | number): string { switch (true) { case typeof x === "string": return x; case typeof x === "number": return x.toFixed(); } }
export function g2(x: string | number): string { switch (true) { case typeof x === "string": return x; } const n: null = x; void n; return ""; }
export function g3(u: U): string { switch (u.kind) { case "a": return ""; case "b": break; case "c": return ""; } const n: null = u; void n; return ""; }
export function g4(u: U): string { let s: string; switch (u.kind) { case "a": s = "1"; break; case "b": s = "2"; break; case "c": s = "3"; break; } return s; }
export function g5(x: string | number): void { switch (typeof x) { case "string": x = 1; break; case "number": break; } const n: null = x; void n; }
export function g6(u: { v: "x" | "y" }): string { switch (u["v"]) { case "x": { const n: null = u.v; void n; return ""; } case "y": return ""; } }
export function g7(u: U | undefined): string { switch (u?.kind) { case "a": return u.a; case undefined: { const n: null = u; void n; return ""; } default: return u.kind; } }
