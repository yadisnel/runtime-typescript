function identity<T>(value: T): T {
  return value;
}
const n: string = identity(1);
const s = identity<string>("a");
const wrongArg = identity<number>("a");
function first<T>(items: T[]): T | undefined {
  return items[0];
}
const f: number | undefined = first(["a"]);
interface Box<T> {
  value: T;
}
const box: Box<number> = { value: "x" };
const bare: Box = { value: 1 };
type Pair<A, B = A> = [A, B];
const pair: Pair<number> = [1, "2"];
function longest<T extends { length: number }>(a: T, b: T): T {
  return a.length >= b.length ? a : b;
}
const l = longest("ab", "c");
const bad = longest(1, 2);
interface Limited<T extends string> {
  key: T;
}
const limited: Limited<number> = { key: 1 };
class Stack<T> {
  private items: T[] = [];
  push(item: T): void {
    this.items.push(item);
  }
  pop(): T | undefined {
    return this.items.pop();
  }
}
const stack = new Stack<number>();
stack.push("x");
const inferred = new Stack();
function map<T, U>(items: T[], f: (item: T) => U): U[] {
  return items.map(f);
}
const lengths: string[] = map(["a"], (x) => x.length);
const list: Array<number> = ["x"];
const missing: Array = [];
function keyOf<T>(value: T): string {
  return value.name;
}
export { n, s, wrongArg, f, box, bare, pair, l, bad, limited, stack, inferred, lengths, list, missing, keyOf };
class Registry<T> {
  static last: T;
  static make(): T {
    return null!;
  }
}
const ok = identity<{ a: number }>({ a: 1 });
export { Registry, ok };
