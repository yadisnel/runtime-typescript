// The structures as JSON and copied by `structuredClone` (023 FR-007).
import { json } from "rt:json";
import { BinaryHeap, BitSet, BTreeMap, Deque, HashMap, HashSet, Vec } from "rt:collections";

interface Place {
  x: number;
  name: string;
}

function copied(): string[] {
  const vec = Vec.from<Place>([{ x: 1, name: "a" }]);
  const map = new HashMap<Place, string[]>([[{ x: 1, name: "a" }, ["one"]]]);
  const set = new HashSet<string>(["a", "b"]);
  const tree = new BTreeMap<number, string>();
  tree.set(2, "two");
  tree.set(1, "one");
  const vecCopy = structuredClone(vec);
  const mapCopy = structuredClone(map);
  const setCopy = structuredClone(set);
  const treeCopy = structuredClone(tree);
  vecCopy.at(0).name = "changed";
  mapCopy.get({ x: 1, name: "a" })?.push("two");
  mapCopy.set({ x: 2, name: "b" }, []);
  setCopy.delete("a");
  treeCopy.set(0, "zero");
  let refused = "copied";
  try {
    structuredClone(new BTreeMap<number, string>((a, b) => a < b ? 1 : -1));
  } catch (error) {
    refused = error instanceof TypeError ? `${error.code}` : "another error";
  }
  return [
    `${vec.at(0).name} ${vecCopy.at(0).name} ${vecCopy instanceof Vec}`,
    `${map.size} ${mapCopy.size} ${map.get({ x: 1, name: "a" })?.join()} ${mapCopy.get({ x: 1, name: "a" })?.join()}`,
    `${set.has("a")} ${setCopy.has("a")} ${setCopy.has("b")}`,
    `${[...tree.keys()].join()} ${[...treeCopy.keys()].join()}`,
    refused,
  ];
}

export function run(): string {
  const deque = new Deque<number>();
  deque.pushBack(1);
  deque.pushBack(2);
  deque.pushFront(0);
  const heap = new BinaryHeap<number>();
  heap.push(3);
  heap.push(1);
  heap.push(2);
  const places = new BTreeMap<string, Place>();
  places.set("b", { x: 1, name: "z" });
  places.set("a", { x: 2, name: "y" });
  const bits = new BitSet(10);
  bits.set(3);
  bits.set(7);
  const text = JSON.stringify(new HashMap<string, number>([["a", 1], ["b", 2]]));
  const again = new HashMap<string, number>(json.parse<[string, number][]>(text));
  return [
    JSON.stringify({ vec: Vec.from<string>(["a"]), set: new HashSet<number>([5]), none: new HashMap<string, number>() }),
    JSON.stringify([deque, structuredClone(deque)]),
    String(heap.length === 3 && JSON.stringify(heap) === JSON.stringify([...heap])),
    JSON.stringify(bits),
    JSON.stringify(places),
    `${text} ${again.get("b")}`,
    ...copied(),
  ].join("\n");
}
