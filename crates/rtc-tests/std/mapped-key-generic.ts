// A copy of an object takes the order of the keys from its type, also when a generic type leaves some of them out.

type Ranks = "fourth" | "third" | "first" | "second";
type Without<K extends string, D> = Record<Exclude<K, D>, number>;
type Only<K extends string, D> = Record<Extract<K, D>, number>;

function without(ranks: Without<Ranks, "fourth">): string {
  return JSON.stringify({ ...ranks });
}

function only(ranks: Only<Ranks, "second" | "fourth" | "last">): string {
  return JSON.stringify({ ...ranks });
}

function rest(ranks: Record<Ranks, number>): string {
  const { third, ...others } = ranks;
  return `${third} ${JSON.stringify(others)}`;
}

export function run(): string {
  return [
    without({ third: 3, first: 1, second: 2 }),
    only({ fourth: 4, second: 2 }),
    rest({ fourth: 4, third: 3, first: 1, second: 2 }),
  ].join("\n");
}
