import { BinaryHeap } from "rt:collections";

/** How many different values the comparison with the counts uses. */
const VALUES = 50;

/** Compares a heap with how many of each value it holds, over operations that a generator of numbers chooses. */
function agrees(steps: number): boolean {
  const heap = new BinaryHeap<number>();
  const held: number[] = [];
  for (let value = 0; value < VALUES; value += 1) {
    held.push(0);
  }
  let seed = 7;
  const next = (limit: number): number => {
    seed = (seed * 48271) % 2147483647;
    return seed % limit;
  };
  for (let step = 0; step < steps; step += 1) {
    if (next(2) === 0) {
      const value = next(VALUES);
      heap.push(value);
      held[value] = (held[value] ?? 0) + 1;
      continue;
    }
    let largest = VALUES - 1;
    while (largest >= 0 && held[largest] === 0) {
      largest -= 1;
    }
    const wanted = largest < 0 ? undefined : largest;
    if (heap.peek() !== wanted || heap.pop() !== wanted) {
      return false;
    }
    if (largest >= 0) {
      held[largest] = (held[largest] ?? 0) - 1;
    }
  }
  return `${heap.length}` === `${held.reduce((all, count) => all + count, 0)}`;
}

export function run(): string {
  const lines: string[] = [];
  const heap = new BinaryHeap<number>();
  lines.push(`${heap.pop()} ${heap.peek()} ${heap.length}`);
  for (const n of [3, 9, 1, 7, 7, 2]) {
    heap.push(n);
  }
  lines.push(`${heap.peek()} ${heap.length} ${heap.pop()} ${heap.pop()} ${heap.pop()} ${heap.pop()} ${heap.length}`);
  heap.clear();
  lines.push(`${heap.length}`);
  let seed = 5;
  for (let i = 0; i < 500; i += 1) {
    seed = (seed * 48271) % 2147483647;
    heap.push(seed % 100);
  }
  let shown = 0;
  let largest = -1;
  for (const n of heap) {
    shown += 1;
    largest = n > largest ? n : largest;
  }
  lines.push(`${shown} ${largest === heap.peek()}`);
  let last = 100;
  let inOrder = true;
  for (let i = 0; i < 300; i += 1) {
    const next = heap.pop() ?? 200;
    inOrder &&= next <= last;
    last = next;
  }
  const rest = heap.intoSortedVec().toArray();
  lines.push(`${inOrder} ${rest.length} ${rest.every((n, i) => i === 0 || rest[i - 1]! <= n)} ${heap.length}`);
  const shortest = new BinaryHeap<string>((a, b) => (a.length < b.length ? 1 : a.length > b.length ? -1 : 0));
  for (const word of ["three", "to", "four", "a"]) {
    shortest.push(word);
  }
  lines.push(`${shortest.pop()} ${shortest.pop()} ${shortest.intoSortedVec().toArray().join(",")}`);
  lines.push(`${agrees(100000)}`);
  return lines.join("\n");
}
