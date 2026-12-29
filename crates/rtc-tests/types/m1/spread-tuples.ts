// Tuples that spread a type parameter: `[...T, 1]` is what `T` turns out to be with what is written around it.
function ended<T extends unknown[]>(list: T): [...T, 1] {
  return [...list, 1];
}
function short<T extends unknown[]>(list: T): [...T, 1] {
  void list;
  return [1];
}
function turned<T extends unknown[]>(pair: [...T, 1]): [1, ...T] {
  const none: null = pair;
  void none;
  return pair;
}
function read<T extends string[]>(pair: [...T, 1]): void {
  pair.length.toFixed();
  const first: null = pair[0];
  for (const one of pair) {
    const each: null = one;
    void each;
  }
  const [start] = pair;
  const taken: null = start;
  void [first, taken];
}

type Ended<T extends unknown[]> = [...T, 1];
const good: Ended<["a"]> = ["a", 1];
const wrong: Ended<["a"]> = ["b", 1];
const open: Ended<string[]> = ["a", 1];
const shown: null = good;

type Between = [boolean, ...string[], number];
const between: Between = [true, "a", 1];
const outside: Between = [true, null, 1];
const [flag] = between;
const flagged: null = flag;

function joined<T extends unknown[], U extends unknown[]>(one: [...T], other: [...U]): [...T, ...U] {
  return [...one, ...other];
}
const three = joined([1, "a"], [true]);
const threeShown: null = three;

function same<T extends unknown[]>(list: [...T]): T {
  return list;
}
const pair = same([1, "a"]);
const pairShown: null = pair;

function passed<T extends unknown[]>(run: (...given: [...T, number]) => void, ...given: T): void {
  run(...given, 1);
  run(...given);
}
passed((text: string, count: number) => void [text, count], "a");
passed((text: string, count: number) => void [text, count], 1);

type Tail<T extends unknown[]> = T extends [unknown, ...infer R] ? R : [];
const tail: Tail<[1, 2, 3]> = [2, 3];
const wrongTail: Tail<[1, 2]> = [3];
type Turned<T extends unknown[]> = T extends [infer H, ...infer R] ? [...Turned<R>, H] : [];
const back: Turned<[1, 2, 3]> = [3, 2, 1];
const wrongBack: Turned<[1, 2]> = [1, 2];

class Chain<T extends unknown[]> {
  constructor(readonly parts: T) {}
  add<U>(part: U): Chain<[...T, U]> {
    return new Chain([...this.parts, part]);
  }
}
const chained: null = new Chain([1]).add("a").parts;

void [ended, short, turned, read, wrong, open, shown, outside, flagged, threeShown, pairShown, tail, wrongTail];
void [back, wrongBack, chained];
