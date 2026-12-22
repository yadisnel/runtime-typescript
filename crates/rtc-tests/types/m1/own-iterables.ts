// A class or an object with an iteration method is iterable; one without it is not.
class Span {
  constructor(readonly from: number, readonly to: number) {}
  *[Symbol.iterator](): Generator<number, void, unknown> {
    for (let i = this.from; i < this.to; i++) {
      yield i;
    }
  }
}

class Bag<T> {
  constructor(private readonly items: T[]) {}
  [Symbol.iterator](): IterableIterator<T> {
    return this.items[Symbol.iterator]();
  }
}

let total = 0;
for (const n of new Span(1, 4)) {
  total += n;
}
for (const s of new Bag(["a", "b"])) {
  total += s.length;
}
const wrong: string[] = [];
for (const n of new Span(0, 1)) {
  wrong.push(n);
}
for (const x of { length: 1 }) {
  total += 1;
}
export { total };
