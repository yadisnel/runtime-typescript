// @environment
// Classes with type arguments that are held in different ways: a call of a method finds the class of its object, and
// takes only what that class does.
class Box<T> {
  readonly items: T[] = [];

  add(v: T): void {
    this.items.push(v);
  }

  each(visit: (v: T) => void): void {
    for (const item of this.items) {
      visit(item);
    }
  }
}

class Outer<T> {
  readonly box = new Box<T>();

  add(v: T): T {
    this.box.add(v);
    return v;
  }
}

function last<T>(items: readonly T[], fallback: T): T {
  let out = fallback;
  for (const item of items) {
    out = item;
  }
  return out;
}

function numbers(): string {
  const a = new Outer<number>();
  a.add(1.5);
  const b = new Outer<i64>();
  b.add(9007199254740993);
  const c = new Outer<u8>();
  c.add(200);
  const d = new Outer<string>();
  d.add("text");
  return `${last(a.box.items, 0)} ${last(b.box.items, 0)} ${last(c.box.items, 0)} ${last(d.box.items, "")}`;
}

function pairs(): string {
  const one = new Box<[string, number]>();
  one.add(["a", 1]);
  const other = new Box<[number, string]>();
  other.add([2, "b"]);
  let out = "";
  one.each(([text, count]) => {
    out += `${text}${count + 1}`;
  });
  other.each(([count, text]) => {
    out += `${count + 1}${text}`;
  });
  return out;
}

export function run(): string {
  return `${numbers()} ${pairs()}`;
}
