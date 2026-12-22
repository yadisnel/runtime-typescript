// What the elements of an object with an iterator are, in a loop, an array pattern and a spread.
type Step = { done: false; value: number } | { done: true; value: undefined };

class Counter {
  private at = 0;
  [Symbol.iterator](): Counter {
    return this;
  }
  next(): Step {
    this.at += 1;
    return this.at > 3 ? { done: true, value: undefined } : { done: false, value: this.at };
  }
}

for (const step of new Counter()) {
  const n: number = step;
  const wrong: string = step;
}
const [first, ...left] = new Counter();
const one: number | undefined = first;
const others: number[] = left;
const texts: string[] = left;
const all: number[] = [...new Counter()];
const set = new Set<string>();
const [name, ...names] = set;
const upper: string | undefined = name?.toUpperCase();
const joined: string = names.join();
const wrongNames: number[] = names;

function either(items: number[] | Iterable<number>): number {
  const [a, ...rest] = items;
  const total: number = rest.length;
  const text: string = a;
  return total;
}

function pair(items: [number, string] | [string, number]): void {
  const [a, ...rest] = items;
  const b: string | number = a;
  const c: [string] | [number] = rest;
  const d: [string] = rest;
}

function generic<T extends Iterable<number>>(items: T): void {
  const [a, ...rest] = items;
  const b: number | undefined = a;
  const c: string[] = rest;
}

function assigned(items: Counter, list: number[], record: { n: number | undefined }): void {
  let n: number | undefined = 0;
  [n] = items;
  const fromIterator: number = n;
  let m: number | undefined = 0;
  [m] = list;
  const fromArray: number = m;
  let k: number | undefined = 0;
  ({ n: k } = record);
  const fromRecord: number = k;
  let j: number | undefined = 0;
  ({ n: j = 1 } = record);
  const withDefault: number = j;
}

function logical(maybe: string | null, list: (number | string)[]): void {
  let n: number | string | null = 1;
  n = list.length > 1 ? "a" : null;
  const afterUnion: number = n;
  let s: string | null = "a";
  s &&= "b";
  const joined: string = s;
  let t: string | null = "a";
  t = maybe;
  const reset: string = t;
  let u: string | number | null = maybe;
  u ??= 4;
  const filled: string | number = u;
  const wrong: string = u;
  let v: string | number | null = maybe;
  v ||= 5;
  const either: string = v;
}
