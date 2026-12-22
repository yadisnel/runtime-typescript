// A rest parameter of a type parameter takes the tuple of the arguments or of the parameters of a function.
declare function run<T, U extends unknown[]>(f: (...args: U) => T, ...args: U): T;
export const a: 0 = run((x: string) => 1, "a"); export const b = run((x: string) => 1, 2); export const c = run((x: string, y: number) => 1, "a", 2);
declare function wrap<A extends unknown[], R>(f: (...args: A) => R): (...args: A) => R;
export const d = wrap((x: string, y: number) => x); d("a", 1); d(1, 1); export const e: 0 = d("a", 1); export const g = wrap(() => 1); g();
export const h = run(() => 1); export const i: 0 = run((x: string | undefined) => x, undefined);
for (const [k, v] of ["a"].entries()) { const n: 0 = k; const s: 0 = v; void [n, s]; } for (const k of [1].keys()) { const n: 0 = k; void n; }
