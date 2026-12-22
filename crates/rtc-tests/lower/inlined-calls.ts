class Point {
  constructor(
    public x: number,
    public y: number,
  ) {}

  size(): number {
    return this.x * this.x + this.y * this.y;
  }

  scaled(by: number): Point {
    return new Point(this.x * by, this.y * by);
  }
}

function sign(n: number): string {
  if (n < 0) {
    return "-";
  }
  return n > 0 ? "+" : "0";
}

function check(n: number): number {
  if (n > 2) {
    throw new Error(`${n} is too large`);
  }
  return n + 1;
}

function refuse(what: string): never {
  throw new Error(`no ${what}`);
}

let steps = 0;

function step(): void {
  steps += 1;
}

function guarded(n: number): string {
  let last = 0;
  try {
    last = check(n);
    step();
    last = check(last);
    step();
  } catch (error) {
    return `${error instanceof Error ? error.message : "?"} after ${last}`;
  }
  return `${last}`;
}

function held(point: Point): number {
  const read = (): number => point.x + point.y;
  return read();
}

function isEven(n: number): boolean {
  return n === 0 ? true : isOdd(n - 1);
}

function isOdd(n: number): boolean {
  return n === 0 ? false : isEven(n - 1);
}

function first(items: number[], wanted: (item: number) => boolean): number | undefined {
  for (const item of items) {
    if (wanted(item)) {
      return item;
    }
  }
  return undefined;
}

export function run(): string {
  const items = [3, 1, 2];
  let total = 0;
  items.forEach((item) => {
    total += item;
  });
  const limit = items.length - 1;
  const doubled = items.map((item, index) => item * 2 + index);
  const kept = doubled.filter((item) => item > limit);
  const sum = kept.reduce((all, item) => all + item, 0);
  let refused = "";
  try {
    if (total > 5) {
      refuse("total");
    }
  } catch (error) {
    refused = error instanceof Error ? error.message : "?";
  }
  const point = new Point(1, 2).scaled(3);
  return [
    sign(-1) + sign(0) + sign(4),
    guarded(0),
    guarded(1),
    guarded(5),
    `${steps}`,
    `${point.size()} ${held(new Point(4, 5))}`,
    `${isEven(10)} ${isOdd(10)}`,
    `${first(items, (item) => item < limit)}`,
    `${total} ${sum} ${kept.length}`,
    refused,
  ].join("|");
}
