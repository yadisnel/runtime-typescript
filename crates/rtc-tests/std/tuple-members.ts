// The members of a list on a tuple: of one type, of several, and one that `Promise.all` gives.
type Same = [number, number, number];
type Mixed = [string, number];

function same(tuple: Same): string[] {
  const seen: string[] = [];
  tuple.forEach((value, at, all) => seen.push(`${at}:${value}/${all.length}`));
  return [
    tuple.join("-"),
    tuple.map((value) => value * 2).join(),
    String(tuple.includes(2)),
    tuple.slice(1).join(),
    seen.join(" "),
    String(tuple.at(-1)),
    String(tuple.indexOf(3)),
    String(tuple.lastIndexOf(1)),
    String(tuple.length),
    tuple.filter((value) => value > 1).join(),
    String(tuple.reduce((sum, value) => sum + value, 0)),
    String(tuple.some((value) => value > 2)),
    String(tuple.every((value) => value > 2)),
    String(tuple.find((value) => value > 1)),
    tuple.concat([9]).join(),
    [...tuple.entries()].map(([at, value]) => `${at}=${value}`).join(),
    [...tuple.keys()].join(),
    [...tuple.values()].join(),
    tuple.toReversed().join(),
    tuple.with(0, 7).join(),
    tuple.toString(),
    `${tuple}`,
  ];
}

function mixed(tuple: Mixed): string[] {
  const seen: string[] = [];
  tuple.forEach((value, at) => seen.push(`${at}:${typeof value}`));
  for (const value of tuple) {
    seen.push(String(value));
  }
  return [
    tuple.join("-"),
    tuple.map((value) => typeof value).join(),
    String(tuple.includes("a")),
    String(tuple.includes(8)),
    tuple.slice().join(),
    seen.join(" "),
    String(tuple.at(0)),
    String(tuple.at(5)),
    String(tuple.indexOf(1)),
    String(tuple.length),
    [...tuple].join(),
    tuple.toString(),
  ];
}

function changed(): string[] {
  const numbers: Same = [3, 1, 2];
  const kept = numbers.sort();
  const lines = [numbers.join(), String(kept === numbers)];
  numbers.reverse();
  lines.push(numbers.join());
  numbers.fill(5, 1);
  lines.push(numbers.join());
  numbers.copyWithin(0, 1);
  lines.push(numbers.join());
  return lines;
}

async function given<T>(value: T): Promise<T> {
  return value;
}

export async function run(): Promise<string> {
  const all = await Promise.all([given("a"), given("b")]);
  const both = await Promise.all([given("a"), given(1)]);
  return [
    ...same([1, 2, 3]),
    ...mixed(["a", 1]),
    ...changed(),
    all.join(" / "),
    both.join(" / "),
    all.map((text) => text.toUpperCase()).join(),
  ].join("\n");
}
