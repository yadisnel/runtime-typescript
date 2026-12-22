// Two instances of a generic type fit as each of its type parameters is used, whatever its methods take.
type R = (n: number) => string;
declare const a: Map<string, () => string>; export const b: Map<string, R> = a;
declare const c: Set<() => string>; export const d: Set<R> = c; export const e: Set<() => string> = d;
class Chain<T> { items: T[] = []; add(item: T): this { this.items.push(item); return this; } each(f: (item: T) => void): void { this.items.forEach(f); } }
declare const f: Chain<() => string>; export const g: Chain<R> = f; export const h: Chain<() => string> = g;
class Plain<T> { items: T[] = []; add(item: T): void { this.items.push(item); } }
declare const i: Plain<() => string>; export const j: Plain<R> = i;
class Sink<T> { constructor(private readonly by: (item: T) => void) {} self(): this { return this; } send: (item: T) => void = (item) => { this.by(item); }; }
declare const k: Sink<R>; export const l: Sink<() => string> = k; export const m: Sink<R> = l;
interface Linked<T> { value: T; next(): this; } declare const n: Linked<1>; export const o: Linked<number> = n; export const p: Linked<1> = o;
declare const q: Map<string, 1>; export const r: Map<string, number> = q; export const s: Map<number, number> = q; export const t: ReadonlyMap<string, number> = q;
export const u: Map<string, () => string> = b; declare const v: Promise<R>; export const x: Promise<() => string> = v; export const y: ReadonlySet<() => string> = d;
// What types a parameter of a function is settled before the function tells anything.
type Pair = readonly unknown[]; type Taking<T extends Pair> = (...from: T) => void;
class Taker<T extends Pair> { from: Taking<T> | undefined; }
declare function createClass<T extends Pair>(f: Taking<T>): Taker<T>;
declare function consumeClass(c: Taker<[string, boolean]>): void;
consumeClass(createClass((str) => str.length));
declare const ta: Taker<Pair>; export const tb: Taker<[string, boolean]> = ta; export const tc: Taker<Pair> = tb;
declare const fa: Taking<Pair>; export const fb: Taking<[string, boolean]> = fa; export const fc: Taking<Pair> = fb;
