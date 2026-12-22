const prices = { apple: 3, pear: 5, "2": 1 };

function open(name: string, n: number, s: symbol): void {
  console.log(prices[name], prices[n], prices[s]);
  prices[name] = 4;
}

function known(name: "apple" | "pear", either: "apple" | "plum"): number {
  const wrong: string = prices[name];
  console.log(prices["kiwi"], prices[either], prices[2], wrong);
  prices["pear"] = 6;
  return prices[name] + prices["apple"];
}

function generic<K extends keyof typeof prices>(key: K, list: number[], text: string): void {
  console.log(prices[key], list[0], text[0]);
}

type Tree = Tree | number;
type Left = Right;
type Right = (Left | string) & number;
type Fine = { next: Fine } | Fine[] | number;

async function ready(): Promise<boolean> {
  return true;
}
const later = ready();
const holder = { run: (): number => 1, wait: later };

function conditions(maybe?: () => void): number {
  if (ready()) {
    return 1;
  }
  if (later && maybe) {
    return holder.run ? 2 : 3;
  }
  if (later) {
    later.then(() => 1);
  }
  if (holder.run) {
    return holder.run();
  }
  if (holder.wait || known) {
    return 4;
  }
  return conditions ? 5 : 6;
}

let target = 1;
(target + 1) = 3;
(target as number) = 4;

export { open, known, generic, conditions, target };
export type { Tree, Left, Fine };

const field = "size";
const box: { size?: { deep?: number } } = {};
let moving: "size" = "size";

const spelled = "spelled" as const;

class Table {
  [spelled] = 1;
  spell = this[spelled];
  ["total"] = 1;
  same = this["total"];
  *[Symbol.iterator](): Generator<number> {
    yield this["total"];
  }
}

if (box[field] && box[field].deep) {
  console.log(box[field].deep.toFixed());
}
if (box[moving]) {
  moving = "size";
  console.log(box[moving].deep);
}
console.log(new Table()[Symbol.iterator]().next(), new Table()[Symbol.asyncIterator]);
export { Table };
