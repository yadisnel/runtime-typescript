// Generic methods whose callback gives a type parameter or the type of the method.
interface Th<Value> { then<V>(f: (value: Value) => V | Th<V>): Th<V> }
declare function mk<R, I>(fn: (input: I) => R | Th<R>): (input: I) => Th<R>;
export function p<V>(g: (value: string) => V | Th<V>): void { const x = mk(g); const n: 0 = x; void n; }
export function q<X>(r: X): Th<X> { return { then(g) { const n: 0 = g; void n; const x = mk(g); const m: 0 = x; void m; return x(r); } }; }
export function a<R>(c: <V>(f: (value: R) => V | Th<V>) => Th<V>): void { const d: <W>(f: (value: R) => W | Th<W>) => Th<W> = c; void d; }
export function b<R>(c: { then<V>(f: (value: R) => V | Th<V>): Th<V> }): void { const d: Th<R> = c; void d; }
export function e(c: { then<V>(f: (value: string) => V | Th<V>): Th<V> }): void { const d: Th<string> = c; void d; }
export function g<R>(c: { then<V>(f: (value: R) => V): Th<V> }): void { const d: { then<V>(f: (value: R) => V): Th<V> } = c; void d; }
export function h<R>(c: { then<V>(f: (value: R) => V): V }): void { const d: { then<W>(f: (value: R) => W): W } = c; void d; }
