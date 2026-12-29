// The type arguments that a call or a `new` writes give the functions inside its arguments their parameters.

type Reader = (text: string) => number | Promise<number>;

class Table<K, V> {
  readonly keys: K[] = [];
  readonly held: V[] = [];
  constructor(entries: Iterable<readonly [K, V]> = []) {
    for (const [key, value] of entries) {
      this.keys.push(key);
      this.held.push(value);
    }
  }
}

function first<T>(items: readonly T[]): T | undefined {
  return items[0];
}

function named<K, V>(entry: { key: K; value: V }): V {
  return entry.value;
}

const table = new Table<string, Reader>([
  ["length", (text) => text.length],
  ["later", async (text) => text.length],
]);
const reader = first<Reader>([(text) => text.length]);
const value = named<string, Reader>({ key: "a", value: (text) => text.length });

const wrongResult = new Table<string, Reader>([["a", (text) => text.trim()]]);
const wrongMember = first<Reader>([(text) => text.size]);
const wrongKey = named<string, Reader>({ key: 1, value: (text) => text.length });
const wrongCount = first<Reader>([(text, other) => text.length]);
const untold = new Table([["a", (text) => 1]]);
const overloaded = new Map<string, Reader>([["a", (text) => text.trim()]]);

console.log(overloaded, table, reader, value, wrongResult, wrongMember, wrongKey, wrongCount, untold);
