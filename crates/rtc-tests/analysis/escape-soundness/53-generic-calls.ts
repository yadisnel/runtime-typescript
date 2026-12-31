// A generic function calls what it gets with a value of its type parameter. It never runs a function that takes an object
// that no type given to the parameter admits, and it runs any other: the one that takes something with a length gets a
// list.
interface Item {
  n: number;
}

class Refused extends Error {
  constructor(private readonly item: Item) {
    super("refused");
  }
  taken(): Item {
    return this.item;
  }
}

interface Parts<T> {
  value: T;
  show: (value: T) => Item;
  refused: (error: Refused) => Item;
}

const kept: unknown[] = [];

function shown<T>(parts: Parts<T>): Item {
  return parts.show(parts.value);
}

function apart(n: number): number {
  const item = { n };
  const parts = {
    value: n,
    show: (value: number) => ({ n: value + item.n }),
    refused: (error: Refused) => {
      kept.push(error);
      return error.taken();
    },
  };
  return shown(parts).n;
}

function lengthOf(sized: { length: number }): Item {
  kept.push(sized);
  return { n: sized.length };
}

function together(text: string): number {
  const own = [text];
  const parts = { value: own, show: lengthOf, refused: (error: Refused) => error.taken() };
  return shown(parts).n;
}

function named(n: number): number {
  const other = { n };
  const parts = {
    each: (name: string) => ({ n: name.length + other.n }),
    refused: (error: Refused) => {
      kept.push(error);
      return error.taken();
    },
  };
  const error = new Refused(other);
  return parts.each("one").n + (n > 4 ? parts.refused(error).n : 0);
}

// The server calls it for each request.
export function fetch(): number {
  return apart(1) + together("two") + named(3);
}
