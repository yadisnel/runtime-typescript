// The structures of `rt:collections` without hashes, which need every bit of an `i64`.
import { BinaryHeap, BTreeMap, Deque, Vec } from "rt:collections";

function ordered(): string[] {
  const tree = new BTreeMap<number, string>();
  const heap = new BinaryHeap<number>();
  for (let at = 0; at < 200; at += 1) {
    const key = (at * 73) % 199;
    tree.set(key, `v${key}`);
    heap.push(key);
  }
  for (let key = 0; key < 199; key += 3) {
    tree.delete(key);
  }
  const keys = [...tree.keys()];
  const top = [heap.pop(), heap.pop(), heap.peek()];
  const reversed = new BTreeMap<string, number>((a, b) => a < b ? 1 : a > b ? -1 : 0);
  ["b", "a", "c"].forEach((key, at) => reversed.set(key, at));
  return [
    `${tree.size} ${keys.slice(0, 6).join()} ${keys.slice(-3).join()} ${tree.get(100)} ${tree.get(3)}`,
    `${keys.every((key, at) => at === 0 || (keys[at - 1] ?? 0) < key)} ${top.join()} ${heap.length}`,
    `${[...reversed.keys()].join("")} ${[...reversed.values()].join("")}`,
  ];
}

function listed(): string[] {
  const deque = new Deque<string>();
  for (const word of ["c", "d", "e"]) {
    deque.pushBack(word);
  }
  deque.pushFront("b");
  deque.pushFront("a");
  const ends = `${deque.popFront()}${deque.popBack()}`;
  const vec = Vec.from<number>([5, 1, 4]);
  vec.push(2);
  let outside = "read";
  try {
    vec.at(9);
  } catch (error) {
    outside = error instanceof RangeError ? "RangeError" : "another error";
  }
  return [`${ends} ${[...deque].join("")} ${deque.length}`, `${[...vec].join()} ${vec.length} ${vec.pop()} ${outside}`];
}

export function run(): string {
  return [...ordered(), ...listed()].join("\n");
}

console.log(run());
