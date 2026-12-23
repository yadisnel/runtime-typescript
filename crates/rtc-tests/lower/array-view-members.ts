type Value = string | number;

function kind(value?: string | Value[] | { name: string }): string {
  if (value === undefined) return "none";
  if (typeof value === "string") return value;
  if (Array.isArray(value)) return `list ${value.length} ${value[0]}`;
  return value.name;
}

function either(value: Value[] | (boolean | number)[]): string {
  return `${value.length} ${value[0]}`;
}

function wider(items: (Value | undefined)[]): string {
  items.push(items[0]);
  return `${items[items.length - 1]}`;
}

function through(items: Value[]): string {
  return wider(items);
}

function first(rows: (Value | undefined)[][]): string {
  const row = rows[0]!;
  rows[0] = rows[1]!;
  rows[1] = row;
  return `${rows[0]![0]}`;
}

function rowsOf(rows: Value[][]): string {
  return first(rows);
}

function names(items: { name: string }[]): string {
  let out = "";
  for (const item of items) out += item.name;
  return out;
}

function lists(items: object[]): object {
  const last = items[1]!;
  items[1] = items[0]!;
  items[0] = last;
  return items[0];
}

function apply(items: ((value: number) => Value)[]): string {
  return `${items[0]!(4)}`;
}

function any(items: unknown[]): string {
  let out = "";
  for (let i = 0; i < items.length; i++) {
    const item = items[i];
    items[i] = item;
    out += typeof item;
  }
  return out;
}

class Counter {
  items: Value[];
  constructor(items: Value[]) {
    this.items = items;
  }
  add(value: Value): number {
    this.items.push(value);
    return this.items.length;
  }
}

export function run(): string {
  const numbers = [1, 2];
  const words = ["a"];
  let out = `${kind(numbers)} ${kind(words)} ${kind("b")} ${kind({ name: "c" })} ${kind()} ${either(numbers)} ${either([true, 2])}`;
  out += ` ${through(numbers)} ${through(words)} ${numbers.length} ${words.length}`;
  const rows = [[1], [2, 3]];
  const texts = [["d"], ["e"]];
  const wide: Value[][] = [[4], ["f"]];
  out += ` ${rowsOf(rows)} ${rowsOf(texts)} ${rowsOf(wide)} ${rows[0]!.length} ${texts[1]![0]}`;
  out += ` ${names([{ name: "g" }, { name: "h" }])}`;
  const pairs: [number, string][] = [[5, "i"], [6, "j"]];
  lists(pairs);
  lists(rows);
  out += ` ${pairs[0]![1]} ${rows[0]![0]}`;
  const twice = [(value: number) => value * 2];
  out += ` ${apply(twice)} ${any(numbers)} ${any(words)} ${any(pairs)}`;
  const counter = new Counter(numbers);
  out += ` ${counter.add(7)} ${numbers[numbers.length - 1]}`;
  return out;
}
