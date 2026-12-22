// A generic function has one copy per list of type arguments, whether it is a declaration, an arrow or a method of a class.
interface Box<T> {
  value: T;
}

function identity<T>(value: T): T {
  return value;
}

function pairOf<A, B>(a: A, b: B): [A, B] {
  return [a, b];
}

function mapAll<T, U>(values: T[], change: (value: T, index: number) => U): U[] {
  const out: U[] = [];
  for (let i = 0; i < values.length; i++) out.push(change(values[i]!, i));
  return out;
}

function get<T, K extends keyof T>(object: T, key: K): T[K] {
  return object[key];
}

function box<T>(value: T): Box<T> {
  return { value };
}

function nested<T>(value: T): Box<Box<T>> {
  const inner = () => box(box(value));
  return inner();
}

class Stack<T> {
  private items: T[] = [];
  push(value: T): this {
    this.items.push(value);
    return this;
  }
  map<U>(change: (value: T) => U): Stack<U> {
    const out = new Stack<U>();
    for (const item of this.items) out.push(change(item));
    return out;
  }
  top(): T | undefined {
    return this.items[this.items.length - 1];
  }
}

export function run(): string {
  const pair = pairOf(1, "b");
  let out = `${identity(3)}${identity("s")}${identity(true)} ${pair[0]}${pair[1]}`;
  for (const text of mapAll([1, 2], (n, i) => `${n * 2}:${i}`)) out += ` ${text}`;
  out += `;${get({ a: 1, b: "z" }, "b")}${get({ a: 1, b: "z" }, "a")} ${nested("n").value.value}`;
  out += `;${new Stack<number>().push(1).push(2).map((n) => `n${n}`).top() ?? "none"}`;
  const twice = <T>(f: (value: T) => T) => (value: T): T => f(f(value));
  out += `;${twice((n: number) => n + 3)(1)}${twice((s: string) => s + "!")("a")}`;
  const same: (n: number) => number = identity;
  return `${out} ${same(6)}`;
}
