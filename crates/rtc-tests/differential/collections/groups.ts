// Maps and sets that change while they are read, their keys, and the lists that they are made of.

interface Item {
  name: string;
  kind: string;
  price: number;
}

const ITEMS: Item[] = [
  { name: "pen", kind: "office", price: 2 },
  { name: "tea", kind: "food", price: 4 },
  { name: "ink", kind: "office", price: 9 },
];

export function run(): string {
  const lines: string[] = [];
  const groups = Map.groupBy(ITEMS, ({ kind }) => kind);
  for (const [kind, items] of groups) {
    lines.push(`${kind}: ${items.map(({ name }) => name).join()}`);
  }

  const numbers = new Map<number, string>([[Number.NaN, "nan"], [0, "zero"], [1, "one"]]);
  numbers.set(-0, "minus");
  lines.push(`${numbers.size} ${numbers.get(Number.NaN)} ${numbers.get(0)} ${[...numbers.keys()].join()}`);

  const seen: string[] = [];
  const live = new Map([["a", 1], ["b", 2], ["c", 3]]);
  for (const [key, value] of live) {
    seen.push(`${key}${value}`);
    if (key === "a") {
      live.delete("b");
      live.set("d", 4);
    } else if (key === "c") {
      live.delete("a");
      live.set("a", 5);
    }
  }
  lines.push(seen.join(" "), [...live].join(" "));

  const kept = new Set([1, 2, 3]);
  const order: number[] = [];
  kept.forEach((value) => {
    order.push(value);
    if (value < 6) {
      kept.delete(value);
      kept.add(value + 3);
    }
  });
  lines.push(order.join(), [...kept].join());

  const [left, right] = [new Set(["x", "y", "z"]), new Set(["z", "w", "x"])];
  const sets = [left.union(right), left.intersection(right), left.difference(right), left.symmetricDifference(right)];
  lines.push(sets.map((set) => [...set].join("")).join(" "));
  lines.push(`${left.isSubsetOf(right)} ${left.isDisjointFrom(new Set(["q"]))} ${left.isSupersetOf(new Set(["y"]))}`);

  const object = {};
  const weak = new WeakMap<object, number>([[object, 1]]);
  lines.push(`${weak.get(object)} ${weak.has({})} ${weak.delete(object)} ${weak.has(object)}`);
  lines.push(String(new Map([["k", new Map([["v", 1]])]]).get("k")?.get("v")));
  return lines.join("\n");
}

console.log(run());
