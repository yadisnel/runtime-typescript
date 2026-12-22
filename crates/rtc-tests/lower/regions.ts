// Where the values live: the frame, the arena and the heap, and the objects that the compiler adds around them.
type Point = { x: number; y: number };
type Tree = number | Tree[];

const kept: Point[] = [];
let last: number[][] = [];
let later: ((n: number, text: string) => string) | null = null;

function local(n: number): number {
  const point = { x: n, y: n + 1 };
  const move = (by: number): number => point.x + point.y + by;
  return move(1);
}

function keep(...points: Point[]): void {
  for (const point of points) kept.push(point);
}

function keepArrays(...lists: number[][]): void {
  last = lists;
}

function count(...lists: number[][]): number {
  return lists.length;
}

function each(run: (...lists: number[][]) => void): void {
  run([1, 2], [3]);
}

// `text` has fewer parameters than the type asks for, so a function around it adapts it.
function adapt(text: (n: number) => string): (n: number, text: string) => string {
  return text;
}

function adapted(base: string): string {
  let calls = 0;
  const text = (n: number): string => {
    calls += 1;
    return base + n + calls;
  };
  const wide = adapt(text);
  later = adapt((n) => `later ${base} ${n}`);
  return wide(1, "") + wide(2, "");
}

// These would live in the frame, but what adapts them may live longer.
function adaptedHere(base: string): string {
  const text = (n: number): string => base + n;
  const wide: (n: number, text: string) => string = text;
  return wide(1, "");
}

type Pair = number | [Pair, Pair];

function sum(pair: Pair): number {
  return typeof pair === "number" ? pair : sum(pair[0]) + sum(pair[1]);
}

function pairs(n: number): number {
  const inner: [Pair, Pair] = [n, 2];
  const outer: [Pair, Pair] = [inner, 3];
  return sum(outer) + sum(inner);
}

function total(tree: Tree): number {
  if (typeof tree === "number") return tree;
  let sum = 0;
  for (const part of tree) sum += total(part);
  return sum;
}

function counters(): (() => number)[] {
  const out: (() => number)[] = [];
  for (let i = 0; i < 3; i++) {
    out.push(() => {
      i += 10;
      return i;
    });
  }
  return out;
}

class Named {
  readonly name: string;
  constructor(...parts: string[]) {
    this.name = `${parts.length}${parts[0]}`;
  }
}

class Derived extends Named {}

export function run(): string {
  let out = `${local(1)} ${local(2)}\n`;
  keep({ x: 1, y: 2 }, { x: 3, y: 4 });
  keepArrays([1], [2, 3]);
  out += `${kept.length} ${kept[1]?.y} ${last.length} ${last[1]?.[1]} ${count([1], [2])}\n`;
  each((...lists) => {
    last = lists;
  });
  each((...lists) => {
    out += `${lists.length} ${lists[0]?.length} `;
  });
  out += `${last[0]?.[1]}\n`;
  out += adapted("base ");
  out += later === null ? "none" : later(7, "");
  out += `\n${total([1, [2, 3], [[4]]])}\n`;
  out += `${adaptedHere("here ")} ${pairs(1)}\n`;
  for (const counter of counters()) out += `${counter()} ${counter()} `;
  out += `${new Named("a", "b").name} ${new Derived("c").name}`;
  return out;
}
