// Collections and iterator helpers written in the language, as the standard library has them.
class Table<K, V> {
  private names: K[] = [];
  private held: V[] = [];

  constructor(entries?: Iterable<readonly [K, V]> | null) {
    if (entries) for (const [key, value] of entries) this.set(key, value);
  }

  get size(): number {
    return this.names.length;
  }

  set(key: K, value: V): this {
    for (let i = 0; i < this.names.length; i++) {
      if (this.names[i] === key) {
        this.held[i] = value;
        return this;
      }
    }
    this.names.push(key);
    this.held.push(value);
    return this;
  }

  entries(): IterableIterator<[K, V]> {
    return new Walk(this.names.length, (at) => [this.names[at]!, this.held[at]!]);
  }

  keys(): IterableIterator<K> {
    return new Walk(this.names.length, (at) => this.names[at]!);
  }

  values(): IterableIterator<V> {
    return new Walk(this.held.length, (at) => this.held[at]!);
  }

  [Symbol.iterator](): IterableIterator<[K, V]> {
    return this.entries();
  }
}

class Walk<T> implements IterableIterator<T> {
  private at = 0;
  constructor(
    private readonly size: number,
    private readonly read: (at: number) => T,
  ) {}

  next(): IteratorResult<T> {
    if (this.at >= this.size) return { done: true, value: undefined };
    return { done: false, value: this.read(this.at++) };
  }

  [Symbol.iterator](): IterableIterator<T> {
    return this;
  }
}

class Mapped<T, U> implements IterableIterator<U> {
  constructor(
    private readonly source: Iterator<T>,
    private readonly change: (value: T) => U,
  ) {}

  next(): IteratorResult<U> {
    const step = this.source.next();
    return step.done ? { done: true, value: undefined } : { done: false, value: this.change(step.value) };
  }

  [Symbol.iterator](): IterableIterator<U> {
    return this;
  }
}

function from<T>(source: Iterable<T>): T[] {
  const out: T[] = [];
  for (const value of source) out.push(value);
  return out;
}

function entriesOf<T>(list: readonly T[]): IterableIterator<[number, T]> {
  return new Walk(list.length, (at) => [at, list[at]!]);
}

function map<T, U>(source: Iterable<T>, change: (value: T) => U): IterableIterator<U> {
  return new Mapped(source[Symbol.iterator](), change);
}

function texts(values: Iterable<string>): string {
  return [...values].join("|");
}

export function run(): string {
  const table = new Table<string, number>();
  table.set("a", 1).set("b", 2).set("a", 3);
  let out = `${table.size}`;
  for (const [key, value] of table) out += ` ${key}${value}`;
  for (const key of table.keys()) out += ` ${key}`;
  const [first, second] = table.values();
  out += `;${first}${second} ${from(table).length} ${from(table.values()).length}`;
  const copy = new Table(table);
  out += `;${copy.set("c", 4).size} ${table.size} ${texts(copy.keys())}`;
  for (const [at, text] of entriesOf(["x", "y"])) out += ` ${at}${text}`;
  out += `;${texts(map(table.values(), (n) => `n${n}`))} ${[...map(copy, ([key]) => key)].length}`;
  const flags = new Table<boolean, string[]>().set(true, ["t"]);
  for (const [flag, list] of flags.entries()) out += ` ${flag ? list[0] : "no"}`;
  return out;
}
