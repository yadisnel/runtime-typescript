class Steps implements Iterable<number> {
  closed = 0;
  private at = 0;

  constructor(private readonly end: number) {}

  [Symbol.iterator](): Steps {
    return this;
  }

  next(): IteratorResult<number> {
    return this.at < this.end ? { done: false, value: this.at++ } : { done: true, value: undefined };
  }

  return(): IteratorResult<number> {
    this.closed++;
    return { done: true, value: undefined };
  }
}

class Table<K, V> {
  private readonly keys: K[] = [];
  private readonly values: V[] = [];

  constructor(entries?: Iterable<readonly [K, V]> | null) {
    for (const [key, value] of entries ?? []) this.set(key, value);
  }

  set(key: K, value: V): this {
    this.keys.push(key);
    this.values.push(value);
    return this;
  }

  text(show: (key: K, value: V) => string): string {
    let out = "";
    for (let i = 0; i < this.keys.length; i++) out += show(this.keys[i]!, this.values[i]!);
    return out;
  }
}

interface Holder {
  readonly items: Iterable<string>;
}

function sum(values: Iterable<number>): number {
  let total = 0;
  for (const value of values) total += value;
  return total;
}

function from<T>(values: Iterable<T>): T[] {
  return [...values];
}

function firstTwo(values: Iterable<number>): string {
  const [a, b = -1, ...rest] = values;
  return `${a ?? "none"},${b},${rest.length}`;
}

function until(values: Iterable<number>, stop: number): number {
  for (const value of values) if (value === stop) return value;
  return -1;
}

function wide(values: Iterable<number>): Iterable<number | string> {
  return values;
}

function shown(values: Iterable<number | string>): string {
  let out = "";
  for (const value of values) out += typeof value === "string" ? `'${value}'` : `${value};`;
  return out;
}

function flat(rows: Iterable<Iterable<number>>): number[] {
  const out: number[] = [];
  for (const row of rows) for (const value of row) out.push(value);
  return out;
}

function either(values: Iterable<number> | number | null): number {
  if (values === null) return -1;
  return typeof values === "number" ? values : sum(values);
}

function grown(): string {
  const list = [1, 2];
  const seen: Iterable<number> = list;
  let out = "";
  for (const value of seen) {
    out += value;
    if (list.length < 4) list.push(value * 10);
  }
  return out;
}

export function run(): string {
  const list = [1, 2, 3];
  const steps = new Steps(4);
  let out = `${sum(list)} ${sum(steps)} ${sum([])} ${sum([4, 5] as [number, number])}`;
  out += ` ${firstTwo(list)} ${firstTwo([7])} ${firstTwo([])} ${firstTwo(new Steps(4))}`;
  const open = new Steps(9);
  out += ` ${until(list, 2)} ${until(open, 3)} ${open.closed} ${until([], 1)}`;
  out += ` ${from("añ😀").length}${from("añ😀")[2]} ${from(new Steps(2)).length}`;
  out += ` ${shown([1, "a"])} ${shown(wide(list))} ${shown(wide(new Steps(2)))} ${shown(list)}`;
  out += ` ${flat([[1], [2, 3], []]).length} ${flat([new Steps(2), [5]]).length}`;
  out += ` ${either(null)} ${either(3)} ${either(list)} ${either(new Steps(3))}`;
  out += ` ${grown()}`;
  out += ` ${new Table([["a", 1], ["b", 2]]).text((k, v) => `${k}${v}`)}`;
  out += ` ${new Table<string, number>().text((k) => k)}|`;
  const holder: Holder = { items: ["x", "y"] };
  out += from(holder.items).length;
  const seen: Iterable<number> = list;
  const again: Iterable<number> = list;
  out += ` ${seen === again} ${seen === list} ${seen instanceof Steps}`;
  const errors: Error[] = [new Error("e"), new TypeError("t")];
  const group = new AggregateError(errors, "both");
  out += ` ${group.message}${group.errors.length}`;
  return out;
}
