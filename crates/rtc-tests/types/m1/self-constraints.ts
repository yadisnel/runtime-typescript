// A constraint may name its own parameter and those after it, and a base takes the defaults of its parameters.
interface Box<T extends Same<T>> { item: T; }
interface Same<T extends Same<T>> { self: T; }
interface Wide<T extends Wide<T>> extends Same<T> { other: Box<T>; }
interface Leaf extends Wide<Leaf> { name: string; }
declare const leaf: Leaf;
export const name: string = leaf.other.item.self.name;
interface Other { name: string; }
export type Wrong = Box<Other>;
export function sum<T extends Record<K, number>, K extends string>(n: number, v: T, k: K): void { k; }
export type Keyed<T extends Record<K, number>, K extends string> = T;
declare function pick<T extends Same<T>>(value: T): T;
export const picked: Leaf = pick(leaf);
export const bad = pick({ self: 1 });
class P<T, U = T[]> { constructor(public one: T, public many: U) {} }
export class Q extends P<string> { constructor() { super("a", ["b"]); } last(): number { return this.many; } }
export class R extends P<string> { constructor() { super("a", "b"); } override many: string[] = []; }
