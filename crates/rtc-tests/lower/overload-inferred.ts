// An implementation with type parameters that its overloads do not have: each call gives them the types that make its
// signature the one of the overload, so what it makes is of the types that the overload says.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

function total(list: number[]): number {
  let sum = 0;
  for (const value of list) sum += value;
  return sum;
}

function wrap(value: string): string[];
function wrap(value: number): number[];
function wrap<T>(value: T): T[] {
  return [value];
}

function none(kind: "text"): string[];
function none(kind: "number"): number[];
function none<T>(kind: string): T[] {
  const out: T[] = [];
  return kind === "" ? out.concat(out) : out;
}

function pairs(keys: string[], values: number[]): { key: string; value: number }[];
function pairs(keys: number[], values: boolean[]): { key: number; value: boolean }[];
function pairs<K, V>(keys: K[], values: V[]): { key: K; value: V }[] {
  const out: { key: K; value: V }[] = [];
  for (let i = 0; i < keys.length; i++) out.push({ key: keys[i]!, value: values[i]! });
  return out;
}

function both<A>(only: A): A[];
function both<A, B>(first: A, second: B): (A | B)[];
function both<T>(first: T, second?: T): T[] {
  return second === undefined ? [first] : [first, second];
}

function turned<V, K>(value: V, key: K): [K, V][];
function turned<K, V>(value: K, key: V): [V, K][] {
  return [[key, value]];
}

function grown(list: number[], change: (value: number) => string): string[];
function grown<T, U>(list: T[], change: (value: T) => U): U[] {
  const out: U[] = [];
  for (const value of list) out.push(change(value));
  return out;
}

function one(value: string): string;
function one(value: string[]): string;
function one<T>(value: T | T[]): T {
  return Array.isArray(value) ? value[0]! : value;
}

interface Maker {
  many(value: number, times: number): number[];
  many(value: string, times: number): string[];
}

class Copies implements Maker {
  many(value: number, times: number): number[];
  many(value: string, times: number): string[];
  many<T>(value: T, times: number): T[] {
    const out: T[] = [];
    for (let i = 0; i < times; i++) out.push(value);
    return out;
  }
  static of(value: number): number[];
  static of(value: string): string[];
  static of<T>(value: T): T[] {
    return [value];
  }
}

class More extends Copies {
  twice(value: string): string[] {
    return super.many(value, 2);
  }
}

class Held<T> {
  constructor(readonly value: T) {}
  beside(other: string): (T | string)[];
  beside(other: number): (T | number)[];
  beside<U>(other: U): (T | U)[] {
    return [this.value, other];
  }
}

export function run(): string {
  const text: string[] = wrap("w");
  show(text.join("+"), total(wrap(2)), wrap("abc")[0]!.length);
  const texts = none("text");
  texts.push("t");
  const numbers = none("number");
  numbers.push(4, 5);
  show(texts.join(), total(numbers));
  show(pairs(["a", "b"], [1, 2]).map((pair) => pair.key + (pair.value + 1)).join());
  show(pairs([1], [true]).map((pair) => `${pair.key + 1}${pair.value}`).join());
  show(total(both(3)), both("x", 1).length, both(1, "x")[1]);
  const [key, value] = turned("v", 7)[0]!;
  show(key + 1, value.length);
  show(grown([1, 2], (item) => `n${item}`).join());
  show(one("s"), one(["r", "q"]).length);
  const copies = new Copies();
  const maker: Maker = copies;
  show(total(copies.many(2, 3)), copies.many("c", 2).join(""), total(maker.many(1, 4)), maker.many("m", 2).join(""));
  show(total(Copies.of(9)), Copies.of("z").join(), new More().twice("u").join(""));
  show(total(new Held(1).beside(2)), new Held("h").beside("i").join(""), new Held(true).beside("j").length);
  const local = inside();
  show(total(local), lines.length);
  return lines.join(" | ");
}

function inside(): number[] {
  function repeated(value: number): number[];
  function repeated(value: string): string[];
  function repeated<T>(value: T): T[] {
    return [value, value];
  }
  return repeated("two").length === 2 ? repeated(6) : [];
}
