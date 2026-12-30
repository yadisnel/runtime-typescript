// The structures that go to another core and come back (023 FR-006): each trip gives a copy.
import { BinaryHeap, BitSet, BTreeMap, Deque, HashMap, HashSet, Vec } from "rt:collections";
import { submitTo } from "rt:core";

// The tests run on one core that says it is two: what goes to the core 1 is copied and comes back to the same core.
const OTHER = 1;

interface Place {
  x: number;
  name: string;
}

async function hashed(): Promise<string[]> {
  const map = new HashMap<Place, string[]>([[{ x: 1, name: "a" }, ["one"]]]);
  const set = new HashSet<string>(["a", "b"]);
  const mapBack = await submitTo(OTHER, () => {
    map.get({ x: 1, name: "a" })?.push("two");
    map.set({ x: 2, name: "b" }, []);
    return map;
  });
  const setBack = await submitTo(OTHER, () => {
    set.delete("a");
    return set;
  });
  return [
    `${map.size} ${map.get({ x: 1, name: "a" })?.join()} | ${mapBack.size} ${mapBack.get({ x: 1, name: "a" })?.join()}`,
    `${set.has("a")} ${set.size} | ${setBack.has("a")} ${setBack.has("b")} ${setBack.size}`,
  ];
}

async function ordered(): Promise<string[]> {
  const tree = new BTreeMap<number, string>();
  const heap = new BinaryHeap<number>();
  for (const key of [2, 3, 1]) {
    tree.set(key, `${key}`);
    heap.push(key);
  }
  const treeBack = await submitTo(OTHER, () => {
    tree.set(0, "0");
    return tree;
  });
  const heapBack = await submitTo(OTHER, () => {
    heap.push(4);
    return heap;
  });
  const reversed = new BTreeMap<number, string>((a, b) => a < b ? 1 : -1);
  reversed.set(1, "one");
  reversed.set(2, "two");
  const orderBack = await submitTo(OTHER, () => {
    reversed.set(3, "three");
    return reversed;
  });
  return [
    `${[...reversed.keys()].join()} | ${[...orderBack.keys()].join()}`,
    `${[...tree.keys()].join()} | ${[...treeBack.keys()].join()}`,
    `${heap.length} ${heap.peek()} | ${heapBack.length} ${heapBack.peek()}`,
  ];
}

async function listed(): Promise<string[]> {
  const vec = Vec.from<Place>([{ x: 1, name: "a" }]);
  const deque = new Deque<number>();
  deque.pushBack(1);
  deque.pushFront(0);
  const bits = new BitSet(10);
  bits.set(3);
  const vecBack = await submitTo(OTHER, () => {
    vec.at(0).name = "changed";
    return vec;
  });
  const dequeBack = await submitTo(OTHER, () => {
    deque.pushFront(-1);
    return deque;
  });
  const bitsBack = await submitTo(OTHER, () => {
    bits.set(7);
    return bits;
  });
  return [
    `${vec.at(0).name} | ${vecBack.at(0).name} ${vecBack instanceof Vec}`,
    `${[...deque].join()} | ${[...dequeBack].join()}`,
    `${JSON.stringify(bits)} | ${JSON.stringify(bitsBack)}`,
  ];
}

export async function run(): Promise<string> {
  return [...await hashed(), ...await ordered(), ...await listed()].join("\n");
}
