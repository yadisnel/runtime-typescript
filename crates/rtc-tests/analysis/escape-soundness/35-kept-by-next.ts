// The `next` of an iterator may keep what it gives, and the `for…of` that calls it cannot tell.
interface Box {
  n: number;
}
const kept: Box[] = [];

class Keeps {
  #left: Box[];
  constructor(left: Box[]) {
    this.#left = left;
  }
  next(): IteratorResult<Box> {
    const value = this.#left.pop();
    if (value === undefined) {
      return { done: true, value: undefined };
    }
    kept.push(value);
    return { done: false, value };
  }
}

class Sum {
  total = 0;
  constructor(from: { [Symbol.iterator](): Iterator<Box> }) {
    for (const { n } of from) {
      this.total += n;
    }
  }
}

function keeps(): number {
  const boxes = [{ n: 1 }];
  return new Sum({ [Symbol.iterator]: () => new Keeps(boxes) }).total;
}

// The server calls it for each request.
export function fetch(): number {
  return keeps();
}
