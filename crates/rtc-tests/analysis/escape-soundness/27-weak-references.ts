// The keys and the values of a weak map and the targets of a reference go to the heap: only the collector says when they
// die. What is only asked for does not.
interface Item {
  n: number;
}
// The server calls it for each request.
export function fetch(): number {
  const notes = new WeakMap<Item, Item>();
  const key = { n: 1 };
  notes.set(key, { n: 2 });
  const marks = new WeakSet<Item>();
  marks.add({ n: 3 });
  const target = { n: 4 };
  const token = { n: 5 };
  const ref = new WeakRef<Item>(target);
  const registry = new FinalizationRegistry<Item>((held) => {
    console.log(held.n);
  });
  registry.register(target, { n: 6 }, token);
  const asked = { n: 7 };
  return (notes.get(key)?.n ?? 0) + (ref.deref()?.n ?? 0) + (notes.has(asked) ? 1 : 0);
}
