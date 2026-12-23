// Methods with overloads: of an object, static, private, overridden, and called through an interface.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

interface Reader {
  read(count: number): string;
  read(name: string): number;
}

class Store implements Reader {
  #items: string[] = ["a", "bc", "def"];

  read(count: number): string;
  read(name: string): number;
  read(key: number | string): string | number {
    return typeof key === "number" ? this.#items.slice(0, key).join("+") : this.#find(key, 0);
  }

  #find(name: string, from: number): number;
  #find(name: string): number;
  #find(name: string, from?: number): number {
    return this.#items.indexOf(name, from ?? 1);
  }

  later(name: string): number {
    return this.#find(name);
  }

  static of(kind: "store"): Store;
  static of(kind: "count"): number;
  static of(kind: "store" | "count"): Store | number {
    return kind === "store" ? new Store() : 3;
  }
}

class Loud extends Store {
  override read(count: number): string;
  override read(name: string): number;
  override read(key: number | string): string | number {
    return typeof key === "number" ? `${super.read(key)}!` : super.read(key) + 100;
  }
}

function written(count: number): string;
function written(name: string): number;
function written(key: number | string): string | number {
  return typeof key === "number" ? `${key}${key}` : key.length;
}

function both(reader: Reader): string {
  return `${reader.read(2).length} ${reader.read("def") / 2}`;
}

export function run(): string {
  const stores: Store[] = [Store.of("store"), new Loud()];
  for (const store of stores) {
    show(store.read(2), store.read("bc"), store.later("a"), both(store));
  }
  show(Store.of("count") + 1);
  const literal: Reader = { read: written };
  show(both(literal), literal.read("abc"));
  return lines.join(" | ");
}
