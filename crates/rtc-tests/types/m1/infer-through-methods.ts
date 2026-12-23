// The type parameters of a method of the value given say nothing of those to infer.
declare function valueOf<Q>(set: ReadonlySet<Q>): Q;
declare function keyOf<K, V>(map: ReadonlyMap<K, V>): [K, V];

interface Chain<T> {
  with<U>(other: Chain<U>): Chain<T | U>;
  readonly first: T;
}
interface Linked<T> {
  with<W>(other: Chain<W>): Chain<T | W>;
  readonly first: T;
}
declare const linked: Linked<string>;
declare function firstOf<T>(chain: Chain<T>): T;

const one: string = valueOf(new Set([1, 2]));
const two: string = valueOf(new Set([1]).union(new Set([true])));
const three: string = keyOf(new Map([[1, true]]));
const four: number = firstOf(linked);
const fine: number = valueOf(new Set([1, 2]));

export { fine, four, one, three, two };
