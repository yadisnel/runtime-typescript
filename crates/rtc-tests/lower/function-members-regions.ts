// What a function gets or gives through `call`, `apply` and `bind` may be kept anywhere, so it is on the heap.
class Box {
  n: number;
  constructor(n: number) {
    this.n = n;
  }
}

const kept: Box[] = [];

function make(): Box {
  return new Box(1);
}

function store(box: Box): void {
  kept.push(box);
}

function storeAll(...boxes: Box[]): void {
  for (const box of boxes) {
    kept.push(box);
  }
}

export function run(): string {
  kept.push(make.call(null));
  store.call(null, new Box(2));
  store.apply(null, [new Box(4)]);
  const first = storeAll.bind(null, new Box(8));
  first(new Box(16));
  let total = 0;
  for (const box of kept) {
    total += box.n;
  }
  return `${total}`;
}
