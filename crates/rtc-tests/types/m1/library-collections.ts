const counts = new Map([["a", 1], ["b", 2]]);
const count: number | undefined = counts.get("a");
counts.set("c", "d");
counts.get(1);
const typed = new Map<string, boolean>();
typed.set("a", true).set("b", 1);
const seen = new Set([1, 2]);
seen.add("x");
const has: boolean = seen.has(1);
for (const [key, value] of counts) {
  const k: string = key;
  const v: string = value;
  console.log(k, v);
}
for (const item of seen) {
  const s: string = item;
  console.log(s);
}
const keys: string[] = [...counts.keys()];
const values: string[] = [...counts.values()];
const entries = [...counts.entries()];
console.log(count, has, keys, values, entries[0]?.[1].toFixed());
class Key {}
const weak = new WeakMap<Key, number>();
weak.set(new Key(), "1");
weak.clear();
const only = new WeakSet<Key>();
only.add(new Key());
counts.forEach((value, key) => {
  const n: string = value;
  console.log(n, key.length);
});
