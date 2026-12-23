// Symbols as the keys of weak collections (019 FR-005), and `new WeakSet()` with no types.

const ONE: unique symbol = Symbol("one");
const OTHER: unique symbol = Symbol("one");
const THIRD: unique symbol = Symbol("one");

export function run(): string {
  const out: string[] = [];
  const names = new WeakMap<symbol, string>([[ONE, "first"]]);
  names.set(OTHER, "second").set(Symbol.iterator, "known");
  out.push(`${names.get(ONE)} ${names.get(OTHER)} ${names.get(Symbol.iterator)} ${names.has(THIRD)}`);
  out.push(`${names.delete(ONE)} ${names.delete(ONE)} ${names.has(ONE)} ${names.has(OTHER)}`);

  const seen = new WeakSet();
  const box = { a: 1 };
  const work = (): number => 3;
  seen.add(box).add(ONE).add(work);
  out.push(`${seen.has(box)} ${seen.has(ONE)} ${seen.has(work)} ${seen.has(OTHER)} ${seen.has({ a: 1 })}`);
  out.push(`${seen.delete(ONE)} ${seen.has(ONE)}`);

  const ref = new WeakRef(ONE);
  out.push(`${ref.deref() === ONE} ${ref.deref()?.description}`);

  const registry = new FinalizationRegistry<string>(() => undefined);
  registry.register(ONE, "held", OTHER);
  out.push(`${registry.unregister(OTHER)} ${registry.unregister(OTHER)}`);

  const mixed = new WeakMap<WeakKey, number>();
  mixed.set(box, 1).set(ONE, 2).set(work, 3);
  out.push(`${mixed.get(box)} ${mixed.get(ONE)} ${mixed.get(work)}`);
  return out.join("\n");
}
