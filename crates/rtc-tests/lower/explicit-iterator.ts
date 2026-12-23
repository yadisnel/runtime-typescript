// `[Symbol.iterator]()` of an array, and of an `Iterable` that is one here and an object there.
class Once implements Iterable<number> {
  [Symbol.iterator](): Iterator<number> {
    return { next: () => ({ done: true, value: undefined }) };
  }
}

function count(values: Iterable<number>): number {
  const iterator = values[Symbol.iterator]();
  let total = 0;
  while (iterator.next().done !== true) {
    total += 1;
  }
  return total;
}

export function run(): string {
  const own = [4, 5][Symbol.iterator]();
  own.next();
  return `${own.next().value} ${count([1, 2])} ${count(new Once())}`;
}
