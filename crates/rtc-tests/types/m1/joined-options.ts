// A literal beside a value of another type has the properties of that one, as missing.
interface Options {
  color: string;
  width: number;
}
export function read(options?: Options) {
  const { color, width } = options || {};
  const size = (options ?? { size: 1 }).size;
  const other = (options ?? { size: 1 }).other;
  const both = options || { color: "a" };
  both.width.toFixed(); // The literal does not have it.
  return [color, width, size, other];
}
export function pick(list: string[] | undefined) {
  const joined = list ? { list } : { other: ["a"] };
  return "list" in joined ? joined.list.length : joined.other.length;
}
export function declared(value: { a: string; b?: undefined } | { b: string; a?: undefined }) {
  return "a" in value ? value.a.length : value.b.length; // Written, `a` may be there and be undefined.
}
interface Nested {
  first?: { second?: string };
}
declare const nested: Nested;
declare function isThere<A>(value: A): value is NonNullable<A>;
export const found = isThere(nested?.first?.second) ? nested.first.second.length : 0;
export const lost = isThere(nested?.first) ? 0 : nested.first.second;
export function emptied<T extends undefined>(value: T) {
  return { ...value };
}
