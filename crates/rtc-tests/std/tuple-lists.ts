// A tuple where a `readonly T[]` is asked for (JD-065): an array with its elements.
interface Named {
  readonly name: string;
}

function joined(list: readonly (string | number)[]): string {
  return `${list.length}: ${list.join("/")}`;
}
function longest(...lists: readonly (readonly string[])[]): number {
  return Math.max(...lists.map((list) => list.length));
}
function names(list: readonly Named[]): string {
  return list.map((one) => one.name).join();
}
function first<T>(list: readonly T[]): T | undefined {
  return list[0];
}
function kind(list: readonly number[] | string): string {
  return typeof list === "string" ? "text" : `list of ${list.length}`;
}
function all(lists: readonly (readonly (string | number)[])[]): string {
  return lists.map(joined).join("; ");
}
class Holder {
  readonly #list: readonly (string | number)[];
  constructor(list: readonly (string | number)[]) {
    this.#list = list;
  }
  text(): string {
    return joined(this.#list);
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const out = (...values: readonly unknown[]): void => {
    lines.push(values.map(String).join(" "));
  };
  const pair: [string, number] = ["a", 1];
  const texts: [string, string, string] = ["x", "y", "z"];
  const frozen = ["k", 2, "v"] as const;
  const people: [Named, { name: string; age: number }] = [{ name: "Ann" }, { name: "Bob", age: 3 }];
  const numbers: [number, number] = [1, 2];
  const pairs: [string, number][] = [["b", 2], ["c", 3]];
  const either: [string, number] | readonly string[] = pairs.length > 1 ? pair : ["none"];
  const held: { list: readonly (string | number)[] } = { list: pair };
  const seen: { readonly list: readonly (string | number)[] } = { list: ["d", 4] satisfies [string, number] };
  const made: { list: [string, number] } = { list: ["e", 5] };
  const wider: { readonly list: readonly (string | number)[] } = made;
  const picked: readonly (string | number)[] = numbers[0] > 0 ? pair : numbers;
  const later: Promise<readonly (string | number)[]> = Promise.resolve(pair);
  const make = (): [string, number] => ["f", 6];
  const maker: () => readonly (string | number)[] = make;

  out(joined(pair), joined(texts), joined(frozen), joined(numbers));
  out(longest(texts, ["a"]), names(people), first(texts), first(pair), first(numbers));
  out(kind(numbers), kind("a"), all(pairs), new Holder(pair).text());
  out(joined(either), joined(held.list), joined(seen.list), joined(wider.list), joined(picked));
  out(joined(await later), joined(maker()), [...held.list, ...wider.list].length);
  for (const one of wider.list) {
    out(typeof one, one);
  }
  const [head, ...rest] = wider.list;
  out(head, rest.length, wider.list.includes(5), wider.list.at(-1), Array.isArray(wider.list));
  out(JSON.stringify(wider));
  return lines.join("\n");
}
