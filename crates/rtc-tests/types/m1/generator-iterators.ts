function* values(): SetIterator<number> {
  yield 1;
}

function* wrong(): SetIterator<number> {
  yield "one";
}

function* ended(): MapIterator<number> {
  yield 1;
  return 2;
}

interface Steps {
  next(): { done?: false; value: number } | { done: true; value: string };
  [Symbol.iterator](): Steps;
}

function* own(): Steps {
  yield 1;
  return "end";
}

function* other(): Steps {
  yield 1;
  return 5;
}

class Twice extends Set<number> {
  override *[Symbol.iterator](): SetIterator<number> {
    for (const value of super.values()) {
      yield value;
    }
  }
}

export { values, wrong, ended, own, other, Twice };
