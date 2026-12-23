import { BinaryHeap, BitSet, Deque, HashMap, HashSet, Vec } from "rt:collections";

// A `for…of` sees the same values as the iterator of the class, also when the body changes the collection (009 FR-007).

const LIMIT = 40;

/** What the iterator gives, called by hand, with `change` run after each value. */
function byHand<T>(iterator: Iterator<T>, change: (step: number) => void, text: (value: T) => string): string {
  let out = "";
  let step = 0;
  for (let given = iterator.next(); given.done !== true && step < LIMIT; given = iterator.next()) {
    out += `${text(given.value)},`;
    change(step);
    step += 1;
  }
  return out;
}

function same(name: string, loop: string, hand: string): string {
  return loop === hand ? `${name} ${loop}` : `${name} differs: ${loop} / ${hand}`;
}

function vec(): string {
  const make = (): Vec<i64> => {
    const made = new Vec<i64>();
    for (let i: i64 = 0; i < 5; i += 1) made.push(i);
    return made;
  };
  const change = (all: Vec<i64>, step: number): void => {
    if (step === 1) all.pop();
    if (step === 2) all.push(9);
  };
  const [one, other] = [make(), make()];
  let loop = "";
  let step = 0;
  for (const value of one) {
    loop += `${value},`;
    change(one, step);
    step += 1;
  }
  return same("vec", loop, byHand(other[Symbol.iterator](), (at) => change(other, at), (value) => `${value}`));
}

function deque(): string {
  const make = (): Deque<string> => {
    const made = new Deque<string>();
    for (const text of ["c", "d", "e"]) made.pushBack(text);
    made.pushFront("b");
    made.pushFront("a");
    return made;
  };
  const change = (all: Deque<string>, step: number): void => {
    if (step === 0) all.popFront();
    if (step === 1) all.pushBack("z");
  };
  const [one, other] = [make(), make()];
  let loop = "";
  let step = 0;
  for (const value of one) {
    loop += `${value},`;
    change(one, step);
    step += 1;
  }
  return same("deque", loop, byHand(other[Symbol.iterator](), (at) => change(other, at), (value) => value));
}

function heap(): string {
  const make = (): BinaryHeap<i64> => {
    const made = new BinaryHeap<i64>();
    for (let i: i64 = 5; i > 0; i -= 1) made.push(i);
    return made;
  };
  const [one, other] = [make(), make()];
  let loop = "";
  let step = 0;
  for (const value of one) {
    loop += `${value},`;
    if (step === 1) one.pop();
    step += 1;
  }
  const change = (at: number): void => {
    if (at === 1) other.pop();
  };
  return same("heap", loop, byHand(other[Symbol.iterator](), change, (value) => `${value}`));
}

function hashSet(): string {
  const make = (): HashSet<i64> => new HashSet<i64>([1, 2, 3, 4, 5, 6]);
  const change = (all: HashSet<i64>, step: number): void => {
    if (step === 0) all.delete(6);
    if (step === 1) all.add(8);
    if (step === 2) {
      all.delete(1);
      all.delete(2);
    }
  };
  const [one, other] = [make(), make()];
  let loop = "";
  let step = 0;
  for (const value of one) {
    loop += `${value},`;
    change(one, step);
    step += 1;
  }
  return same("set", loop, byHand(other[Symbol.iterator](), (at) => change(other, at), (value) => `${value}`));
}

function hashMap(): string {
  const make = (): HashMap<string, number> => new HashMap<string, number>([["a", 1], ["b", 2], ["c", 3], ["d", 4]]);
  const change = (all: HashMap<string, number>, step: number): void => {
    if (step === 0) all.delete("d");
    if (step === 1) all.set("a", 10);
    if (step === 2) all.set("e", 5);
  };
  const [one, other] = [make(), make()];
  let loop = "";
  let step = 0;
  for (const [key, value] of one) {
    loop += `${key}${value},`;
    change(one, step);
    step += 1;
  }
  const text = (entry: [string, number]): string => `${entry[0]}${entry[1]}`;
  return same("map", loop, byHand(other[Symbol.iterator](), (at) => change(other, at), text));
}

function bitSet(): string {
  const make = (): BitSet => {
    const made = new BitSet(200);
    for (const at of [0, 63, 64, 130, 199] as i64[]) made.set(at);
    return made;
  };
  const change = (all: BitSet, step: number): void => {
    if (step === 0) all.clear(64);
    if (step === 1) all.set(127);
    if (step === 2) all.set(3);
  };
  const [one, other] = [make(), make()];
  let loop = "";
  let step = 0;
  for (const value of one) {
    loop += `${value},`;
    change(one, step);
    step += 1;
  }
  return same("bits", loop, byHand(other[Symbol.iterator](), (at) => change(other, at), (value) => `${value}`));
}

function empty(): string {
  let steps = 0;
  for (const value of new Vec<i64>()) steps += Number(value) + 1;
  for (const value of new HashSet<string>()) steps += value.length + 1;
  for (const value of new BitSet()) steps += Number(value) + 1;
  for (const value of new BitSet(64)) steps += Number(value) + 1;
  return `empty ${steps}`;
}

export function run(): string {
  return [vec(), deque(), heap(), hashSet(), hashMap(), bitSet(), empty()].join("\n");
}
