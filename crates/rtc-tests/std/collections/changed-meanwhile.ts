// A function of the program that changes the collection it was called for: the collection never reads outside of what
// it has, and an error in the middle loses nothing.
import {
  BinaryHeap,
  BTreeMap,
  type Hashable,
  type Hasher,
  HashMap,
  HashSet,
  Vec,
} from "rt:collections";

function outcome(body: () => string): string {
  try {
    return body();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "other";
  }
}

function order(a: string, b: string): i32 {
  return a < b ? -1 : a > b ? 1 : 0;
}

function names(count: number): string[] {
  return Array.from({ length: count }, (_, i) => `name ${100 + ((i * 37) % count)}`);
}

/** Calls `act` in the call number `at`. */
function once(at: number, act: () => void): () => void {
  let calls = 0;
  return () => {
    calls += 1;
    if (calls === at) {
      act();
    }
  };
}

function fail(): void {
  throw new RangeError("fail");
}

function lists(): string[] {
  const emptied = (
    run: (list: Vec<string>, compare: (a: string, b: string) => i32) => void,
    at: number,
  ): string => outcome(() => {
    const list = Vec.from(names(60));
    const act = once(at, () => {
      list.clear();
      list.shrinkToFit();
    });
    run(list, (a, b) => {
      act();
      return order(a, b);
    });
    const isSorted = list.toArray().every((name, i, all) => i === 0 || (all[i - 1] ?? "") <= name);
    return `${list.length} ${isSorted}`;
  });
  const failed = (
    run: (list: Vec<string>, compare: (a: string, b: string) => i32) => void,
  ): string => {
    const list = Vec.from(names(60));
    const act = once(150, fail);
    const how = outcome(() => {
      run(list, (a, b) => {
        act();
        return order(a, b);
      });
      return "sorted";
    });
    return `${how} ${list.length} ${new HashSet(list).size}`;
  };
  const twice = Vec.from([1, 2, 3]);
  twice.extend(twice);
  return [
    emptied((list, compare) => list.sort(compare), 150),
    emptied((list, compare) => list.sortUnstable(compare), 150),
    emptied((list, compare) => list.binarySearch("name 131", compare), 2),
    failed((list, compare) => list.sort(compare)),
    failed((list, compare) => list.sortUnstable(compare)),
    twice.toArray().join(),
  ];
}

function heaps(): string[] {
  const changed = (at: number, act: (heap: BinaryHeap<string>) => void): string => {
    const heap: BinaryHeap<string> = new BinaryHeap<string>((a, b): i32 => {
      step();
      return order(a, b);
    });
    const step = once(at, () => act(heap));
    let popped = 0;
    const how = outcome(() => {
      for (const name of names(40)) {
        heap.push(name);
      }
      while (heap.pop() !== undefined) {
        popped += 1;
      }
      return "done";
    });
    return `${how} ${popped + Number(heap.length)}`;
  };
  return [
    changed(1000, fail),
    changed(30, (heap) => heap.clear()),
    changed(150, (heap) => heap.clear()),
    changed(150, fail),
  ];
}

function trees(): string[] {
  const changed = (at: number, act: (tree: BTreeMap<string, number>) => void): string => {
    const tree: BTreeMap<string, number> = new BTreeMap<string, number>((a, b): i32 => {
      step();
      return order(a, b);
    });
    const step = once(at, () => act(tree));
    const add = (): void => names(200).forEach((name, i) => tree.set(name, i));
    const how = outcome(() => {
      add();
      for (const name of names(200)) {
        tree.delete(name);
      }
      return "done";
    });
    const left = [...tree.keys()];
    const isWhole = left.length === Number(tree.size) && left.every((name) => tree.has(name));
    for (const name of left) {
      tree.delete(name);
    }
    add();
    return `${how} ${isWhole} ${tree.size}`;
  };
  return [
    changed(100_000, fail),
    changed(900, (tree) => tree.clear()),
    changed(2500, (tree) => tree.clear()),
    changed(2500, fail),
    changed(3001, fail),
    changed(2500, (tree) => {
      tree.delete("name 150");
    }),
  ];
}

let onEquals = (): void => {};

class Key implements Hashable {
  constructor(readonly name: string) {}

  hash(h: Hasher): void {
    h.writeString(this.name);
  }

  equals(other: Key): boolean {
    onEquals();
    return this.name === other.name;
  }
}

function tables(): string[] {
  const map = new HashMap(names(50).map((name, i): [Key, number] => [new Key(name), i]));
  const set = new HashSet(names(50));
  onEquals = () => map.clear();
  const read = outcome(() => `${map.get(new Key("name 120"))}`);
  onEquals = () => {};
  for (const name of names(50)) {
    map.set(new Key(name), 1);
  }
  const kept = outcome(() => {
    map.retain(() => {
      map.clear();
      return false;
    });
    return "kept";
  });
  const left = outcome(() => {
    set.retain(() => {
      set.clear();
      return false;
    });
    return "kept";
  });
  return [read, kept, left, `${map.size} ${set.size}`];
}

function arrays(): string {
  const list: { toString(): string }[] = [];
  for (let i = 0; i < 20; i += 1) {
    list.push({
      toString: () => {
        list.length = 1;
        return `${20 - i}`;
      },
    });
  }
  return outcome(() => `${list.toSorted().length} ${list.sort().length}`);
}

export function run(): string {
  return [...lists(), ...heaps(), ...trees(), ...tables(), arrays()].join("\n");
}
