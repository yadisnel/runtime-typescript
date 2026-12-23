const lines: string[] = [];
function note(...parts: readonly unknown[]): void {
  lines.push(parts.map((part) => `${part}`).join(" "));
}

/** An iterator that does not extend `Iterator` and tells what is asked of it. */
class Plain {
  private left: number;

  constructor(private readonly name: string, count: number) {
    this.left = count;
  }

  next(): IteratorResult<number, undefined> {
    note(this.name, "next");
    if (this.left === 0) {
      return { done: true, value: undefined };
    }
    this.left -= 1;
    return { done: false, value: this.left };
  }

  return(): IteratorResult<number, undefined> {
    note(this.name, "return");
    return { done: true, value: undefined };
  }
}

/** An object that gives an iterator of the program. */
class Bag {
  constructor(private readonly count: number) {}

  [Symbol.iterator](): Iterator<number, undefined> {
    return new Plain("bag", this.count);
  }
}

function attempt(work: () => void): void {
  try {
    work();
  } catch (error) {
    note(error instanceof Error ? `${error.name} ${error.message}` : "?");
  }
}

function sources(): void {
  note(Iterator.from([1, 2, 3]).map((value) => value * 2).toArray());
  note(Iterator.from("añ𝄞").toArray().join("|"));
  note(Iterator.from(new Set(["a", "b"])).toArray());
  note(Iterator.from(new Map([["k", 1]])).map(([key, value]) => `${key}=${value}`).toArray());
  note(Iterator.from(new Bag(2)).toArray());
  const plain = Iterator.from(new Plain("plain", 3));
  note(plain instanceof Iterator, plain.take(2).toArray());
  const list = [1, 2].values();
  note(Iterator.from(list) === list);
  const closed = Iterator.from(new Plain("closed", 3));
  for (const value of closed) {
    note(value);
    break;
  }
}

function flat(): void {
  const numbers = [1, 2, 3];
  note(numbers.values().flatMap((value) => [value, value * 10]).toArray());
  note(numbers.values().flatMap((value, index) => new Set([value + index])).toArray());
  note(numbers.values().flatMap((value) => new Plain(`p${value}`, 1)).toArray());
  note(numbers.values().flatMap((value) => (value === 2 ? [] : new Bag(1))).toArray());
  note(numbers.values().flatMap((value) => numbers.values().take(value)).take(4).toArray());
  attempt(() => note(numbers.values().flatMap((value) => `${value}`).toArray()));
}

function closing(): void {
  const outer = Iterator.from(new Plain("outer", 2));
  for (const value of outer.flatMap(() => new Plain("inner", 2))) {
    note(value);
    break;
  }
  attempt(() => {
    Iterator.from(new Plain("thrown", 2))
      .flatMap((value): number[] => {
        throw new RangeError(`no ${value}`);
      })
      .toArray();
  });
}

export function run(): string {
  sources();
  flat();
  closing();
  return lines.join("\n");
}
