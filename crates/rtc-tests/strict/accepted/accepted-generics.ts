// milestone: M1
interface Box<T> {
  value: T;
}

function wrap<T>(value: T): Box<T> {
  return { value };
}

function longest<T extends { length: number }>(a: T, b: T): T {
  return a.length >= b.length ? a : b;
}

function first<T, D = undefined>(items: T[], fallback: D): T | D {
  return items.length > 0 ? (items[0] as T) : fallback;
}

class Stack<T> {
  private items: T[] = [];
  push(item: T): this {
    this.items.push(item);
    return this;
  }
  pop(): T | undefined {
    return this.items.pop();
  }
  get size(): number {
    return this.items.length;
  }
}

function main(): void {
  console.log(wrap(3).value, wrap("x").value);
  console.log(longest("abc", "de"), longest([1, 2], [3]).length);
  console.log(first([5, 6], 0), first<number, string>([], "none"));
  const s = new Stack<string>().push("a").push("b");
  console.log(s.pop(), s.size);
}

main();
