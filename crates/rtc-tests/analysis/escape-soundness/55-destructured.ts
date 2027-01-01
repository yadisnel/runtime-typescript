// The name that a pattern takes out of an object is that of a method of another class, which nothing calls. The object
// that the property holds is none of that class. In the last function the pattern takes a method out of its own class,
// and what it keeps goes to the heap.
interface Item {
  n: number;
}

const kept: Item[] = [];

class Page {
  size = 0;
  add(item: Item): number {
    this.size += item.n;
    return this.size;
  }
}

class Output {
  readonly page: Page;
  constructor(page: Page) {
    this.page = page;
  }
}

class Served {
  readonly #parts: Item[] = [];
  part(item: Item): number {
    return this.#parts.push(item);
  }
  async page(): Promise<Item[]> {
    return this.#parts;
  }
}

class Keeper {
  static readonly keep = (item: Item): void => {
    kept.push(item);
  };
}

function declared(n: number): number {
  const output = new Output(new Page());
  const { page } = output;
  return page.add({ n });
}

function assigned(n: number): number {
  const output = new Output(new Page());
  let page: Page;
  ({ page } = output);
  return page.add({ n });
}

function taken(n: number): number {
  const { keep } = Keeper;
  keep({ n });
  return n;
}

// The server calls it for each request.
export function fetch(): number {
  const served = new Served();
  return declared(1) + assigned(2) + taken(3) + served.part({ n: 4 });
}
