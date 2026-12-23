// Function values given to functions: what they get and return is resolved where they are made.
interface Item {
  n: number;
}
const kept: Item[] = [];
function visit(items: Item[], f: (item: Item) => void): void {
  for (const item of items) {
    f(item);
  }
}
function make(f: () => Item): Item {
  return f();
}
function twice(f: (item: Item) => void): void {
  visit([{ n: 1 }], f);
}
// The server calls it for each request.
export function fetch(): number {
  let sum = 0;
  twice((item) => {
    sum += item.n;
  });
  visit([{ n: 2 }], (item) => {
    kept.push(item);
  });
  kept.push(make(() => ({ n: 3 })));
  const own = make(() => ({ n: 4 }));
  return sum + own.n;
}
