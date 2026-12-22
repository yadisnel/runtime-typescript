// What `instanceof` and a type predicate leave of unions, type parameters and classes of the library.
class A { a = 1; } class B extends A { b = 2; } class C { c = "x"; } class G<T> { g: T[] = []; }
interface I { a: number }
type U = A | C | string;
export function a(x: U): void { if (x instanceof A) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function b(x: U): void { if (x instanceof B) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function c<T extends A>(x: T | string): void { if (x instanceof A) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function d<T>(x: T): void { if (x instanceof A) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function e(x: I): void { if (x instanceof B) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function f(x: G<number> | string): void { if (x instanceof G) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function g(x: Map<string, number> | Set<string>): void { if (x instanceof Map) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function h(x: unknown): void { if (x instanceof Error) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } if (x instanceof TypeError) { const n: 0 = x; void n; } }
export function i(x: Error | TypeError | string): void { if (x instanceof TypeError) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function j(x: C): void { if (x instanceof A) { const n: 0 = x; void n; } }
declare function isA(v: unknown): v is A; declare function isT(v: unknown): v is true; declare function isO(v: unknown): v is { a?: number; z?: string }; declare function isSN(v: unknown): v is string | number;
export function k(x: U | boolean): void { if (isA(x)) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } if (isT(x)) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function l(x: { q: 1 } | undefined): void { if (isO(x)) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function m<T extends string | number | boolean>(x: T): void { if (isSN(x)) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function n(x: "a" | "b" | 1 | null): void { if (isSN(x)) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
export function o(x: Date | number[]): void { if (x instanceof Date) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } if (x instanceof Array) { const n: 0 = x; void n; } else { const n: 0 = x; void n; } }
