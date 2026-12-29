// Closures that share their variables, those of each turn of a loop, recursion and functions given back.

function counter(): { next(): number; reset(to: number): void } {
  let count = 0;
  return {
    next: () => (count += 1),
    reset(to: number): void {
      count = to;
    },
  };
}

function memoized(compute: (n: number, again: (n: number) => number) => number): (n: number) => number {
  const known = new Map<number, number>();
  const read = (n: number): number => {
    const found = known.get(n);
    if (found !== undefined) {
      return found;
    }
    const value = compute(n, read);
    known.set(n, value);
    return value;
  };
  return read;
}

function curried(a: number): (b: number) => (c: number) => number {
  return (b) => (c) => a * 100 + b * 10 + c;
}

function defaults(first: number, second = first + 1, third: () => number = () => first + second): string {
  first += 10;
  return `${first} ${second} ${third()}`;
}

export function run(): string {
  const lines: string[] = [];
  const [one, two] = [counter(), counter()];
  one.next();
  one.next();
  two.reset(9);
  lines.push(`${one.next()} ${two.next()}`);
  const turns: (() => string)[] = [];
  for (let at = 0, twice = 0; at < 3; at += 1, twice = at * 2) {
    turns.push(() => `${at}:${twice}`);
    at += 0;
  }
  for (const name of ["x", "y"]) {
    turns.push(() => name);
  }
  let shared = 0;
  while (shared < 2) {
    const own = shared;
    turns.push(() => `${own}/${shared}`);
    shared += 1;
  }
  lines.push(turns.map((turn) => turn()).join());
  lines.push(`${memoized((n, again) => n < 2 ? n : again(n - 1) + again(n - 2))(80)} ${curried(1)(2)(3)}`);
  lines.push(defaults(1), defaults(1, 5), defaults(1, undefined, () => 0));
  const compose = <T>(...steps: ((value: T) => T)[]) => (value: T): T => steps.reduce((held, step) => step(held), value);
  lines.push(`${compose<number>((n) => n + 1, (n) => n * 2)(5)} ${compose<string>()("same")}`);
  return lines.join("\n");
}

console.log(run());
