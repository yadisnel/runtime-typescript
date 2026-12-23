// `[Symbol.iterator]()` of values that may be of several kinds: unions, type parameters and iterators that are kept.
const kept: Iterator<number>[] = [];

function keep(): void {
  kept.push([7, 8][Symbol.iterator]());
}

function mixed(values: number[] | Set<string>): string {
  return String(values[Symbol.iterator]().next().value);
}

function three(values: number[] | string | Set<number>): string {
  return String(values[Symbol.iterator]().next().value);
}

function pairs(values: [string, number] | boolean[]): string {
  return String(values[Symbol.iterator]().next().value);
}

function bounded<T extends Iterable<string>>(values: T): string {
  return String(values[Symbol.iterator]().next().value);
}

function listed<T extends readonly number[]>(values: T): string {
  return String(values[Symbol.iterator]().next().value);
}

function generic<A, B>(values: A[] | B[] | Set<A>): string {
  return String(values[Symbol.iterator]().next().value);
}

export function run(): string {
  keep();
  const lines = [String(kept[0]?.next().value), mixed([1]), mixed(new Set(["s"]))];
  lines.push(three([1]), three("x"), three(new Set([2])), pairs(["a", 1]), pairs([true]));
  lines.push(bounded(["a"]), bounded("x"), bounded(new Set(["z"])), listed([1, 2]));
  lines.push(generic<number, string>([1]), generic<number, string>(new Set([5])), generic<number, string>(["x"]));
  lines.push(generic<number, number>(new Set([6])));
  return lines.join(" ");
}
