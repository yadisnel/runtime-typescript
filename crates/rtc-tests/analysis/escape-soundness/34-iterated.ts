// What a `for…of` goes over stays in the request, also when a parameter takes any object with an iterator: every class with a
// `next` that may be there gives its step to who asked for it.
interface Box {
  n: number;
}
class Steps {
  #left: Box[];
  constructor(left: Box[]) {
    this.#left = left;
  }
  next(): IteratorResult<Box> {
    const value = this.#left.pop();
    return value === undefined ? { done: true, value: undefined } : { done: false, value };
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

interface Cell {
  m: number;
}
class Cells {
  #left: Cell[];
  constructor(left: Cell[]) {
    this.#left = left;
  }
  next(): IteratorResult<Cell> {
    const value = this.#left.pop();
    return value === undefined ? { done: true, value: undefined } : { done: false, value };
  }
}

class Row {
  readonly #cells: Cell[];
  constructor(cells: Cell[]) {
    this.#cells = cells;
  }
  [Symbol.iterator](): Cells {
    return new Cells(this.#cells);
  }
}

function own(): number {
  let total = 0;
  for (const { m } of new Row([{ m: 3 }])) {
    total += m;
  }
  return total;
}

function read(): number {
  const boxes = [{ n: 1 }];
  return new Sum({ [Symbol.iterator]: () => new Steps(boxes) }).total;
}

// The server calls it for each request.
export function fetch(): number {
  return read() + own();
}
