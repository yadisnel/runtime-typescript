// The name of a method is that of an accessor of another class and of a property of a literal. Its call runs the method
// and none of the functions that the object holds; the call of an accessor of the class itself may run any function
// that it gives.
interface Item {
  n: number;
}

const kept: Item[] = [];

function keep(item: Item): void {
  kept.push(item);
}

class List {
  readonly #items: Item[] = [];
  readonly #write: (item: Item) => void;
  constructor(write: (item: Item) => void) {
    this.#write = write;
  }
  place(item: Item): number {
    return this.#items.push(item);
  }
  end(item: Item): void {
    this.#write(item);
  }
}

class Kept {
  readonly #write: (item: Item) => void;
  constructor(write: (item: Item) => void) {
    this.#write = write;
  }
  get place(): (item: Item) => void {
    return this.#write;
  }
}

function method(n: number): number {
  const list = new List(keep);
  return list.place({ n });
}

function accessor(n: number): number {
  const other = new Kept(keep);
  other.place({ n });
  return n;
}

// The server calls it for each request.
export function fetch(): number {
  const other = { place: 3 };
  return method(1) + accessor(2) + other.place;
}
