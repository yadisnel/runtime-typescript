// Symbols as keys of the weak collections and as targets of the weak references.
const first: unique symbol = Symbol("first");
const second: unique symbol = Symbol("second");
const third: unique symbol = Symbol("first");

export function run(): string {
  const out: string[] = [];
  const names = new WeakMap<symbol, string>([[first, "one"]]);
  names.set(second, "two");
  out.push(`${names.get(first)} ${names.get(second)} ${names.get(third)} ${names.has(first)}`);
  out.push(`${names.delete(first)} ${names.has(first)} ${names.delete(first)}`);
  const mixed = new WeakSet();
  const key = { a: 1 };
  mixed.add(key).add(second);
  out.push(`${mixed.has(key)} ${mixed.has(second)} ${mixed.has(first)} ${mixed.has({ a: 1 })}`);
  const reference = new WeakRef(second);
  out.push(`${reference.deref()?.description} ${reference.deref() === second}`);
  const either: symbol | { a: number } = out.length > 100 ? key : first;
  const kinds = new WeakMap<symbol | { a: number }, number>();
  kinds.set(either, 1).set(key, 2);
  out.push(`${kinds.get(first)} ${kinds.get(key)} ${kinds.get(second)}`);
  return out.join("\n");
}
