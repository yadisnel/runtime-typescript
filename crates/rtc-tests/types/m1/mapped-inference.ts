// A call infers through a mapped type: the keys, the values and the type a value was mapped from.
type F<U, R> = (user: U, resource: R) => boolean;
declare function policy<U, R, A extends string>(rules: Record<A, F<U, R>>): (action: A, user: U, resource: R) => boolean;
const may = policy({ edit: (user: { id: string }, post: { author: string }) => user.id === post.author });
export const one: boolean = may("edit", { id: "a" }, { author: "a" }); export const two = may("read", { id: "a" }, { author: "a" }); export const three = may("edit", { id: 1 }, { author: "a" });
declare function values<K extends string, V>(from: Record<K, V>): V[]; export const v: number[] = values({ a: 1, b: 2 }); export const w: string[] = values({ a: 1, b: 2 });
declare function keys<K extends string>(from: Record<K, unknown>): K[]; export const k: ("a" | "b")[] = keys({ a: 1, b: 2 }); export const l: "a"[] = keys({ a: 1, b: 2 });
declare function mapped<K extends string, V>(from: { [P in K]: V }): K; export const m: "a" = mapped({ a: 1 }); export const n: "b" = mapped({ a: 1 });
declare function part<T>(from: Partial<T>): T; export const q: { a: number } = part({ a: 1 }); export const r: { a: string } = part({ a: 1 });
declare function frozen<T>(from: Readonly<T>): T; export const s: { a: number } = frozen({ a: 1 }); export const t: { a: string } = frozen({ a: 1 });
declare const known: { a: 1; b: "b" }; export const z: (1 | "b")[] = values(known); export const zz: 1[] = values(known);
class Rules<U, A extends string> { constructor(private readonly by: Record<A, (user: U) => boolean>) {} can(user: U, action: A): boolean { return this.by[action](user); } }
const rules = new Rules({ read: (user: { id: string }) => user.id !== "", write: () => false }); export const c1 = rules.can({ id: "a" }, "read"); export const c2 = rules.can({ id: 1 }, "read"); export const c3 = rules.can({ id: "" }, "no");
// Before the call gives its keys, a mapped type is read by them.
export function f1<K extends string, V>(obj: { [P in K]: V }, k: K, other: string): V {
  const has = k in obj; let k1: K; for (k1 in obj) { const x1: V = obj[k1]; console.log(x1); }
  for (const k2 in obj) { const x2: V = obj[k2]; const x3: string = obj[k2]; console.log(x2, x3); }
  const { [k]: one } = obj; const two: V = one; const three: string = one; console.log(has, two, three, other); return obj[k];
}
export function f2<K extends string>(obj: Record<K, number>, k: K): number { obj[k] = 1; obj[k] = "a"; const o: object = obj; console.log(o); return obj[k].toFixed(); }
export function f3<T extends object>(obj: Readonly<T>, some: Partial<T>, k: keyof T): T[keyof T] { const a: T[keyof T] | undefined = some[k]; console.log(a); return obj[k]; }
