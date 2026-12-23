// Overloads with type parameters: as many as the implementation, fewer, more and none.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

function first<T>(list: T[]): T | undefined;
function first<T>(list: T[], fallback: T): T;
function first<T>(list: T[], fallback?: T): T | undefined {
  return list.length > 0 ? list[0] : fallback;
}

function wrap(value: string): string;
function wrap<T>(value: T, times: number): T[];
function wrap<T>(value: T, times?: number): T | T[] {
  if (times === undefined) return value;
  const out: T[] = [];
  for (let i = 0; i < times; i++) out.push(value);
  return out;
}

function told(only: string): string;
function told<A, B extends string>(first: A, second: B): B;
function told(first: unknown, second?: string): string {
  return second ?? `${typeof first} alone`;
}

function shown(value: number): string;
function shown(value: boolean): string;
function shown<T extends number | boolean>(value: T): string {
  return typeof value === "number" ? `${value * 2}` : String(value);
}

class Bag<T> {
  #held: T[];
  constructor(held: T[]) {
    this.#held = held;
  }
  take(): T | undefined;
  take<U>(change: (value: T) => U): U | undefined;
  take<U>(change?: (value: T) => U): T | U | undefined {
    const value = this.#held.pop();
    return change === undefined || value === undefined ? value : change(value);
  }
}

export function run(): string {
  show(first([3, 4]), first<string>([]), first(["x"], "y").length, first([], 5));
  show(shown(1.5), shown(true));
  const bag = new Bag([1, 2, 3]);
  show(bag.take(), bag.take((value) => `n${value}`)?.length, bag.take(), bag.take());
  const kept = wrap(1, 2);
  show(kept.length, kept[1]! + 1, wrap("w").length);
  show(told("a"), told(1, "b"), told<boolean, string>(true, "c"));
  return lines.join(" | ");
}
