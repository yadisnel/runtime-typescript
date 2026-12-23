// The members of an array whose type is a union of arrays, each held in its own way.

type Mixed = number[] | string[] | boolean[];

function described(list: Mixed): string {
  const texts = list.map((value, index) => `${index}:${typeof value}:${value}`);
  const joined = list.join("-");
  const seen: string[] = [];
  list.forEach((value) => {
    seen.push(String(value));
  });
  return `${texts.join(",")} ${joined} ${seen.length} ${list.slice(1).length} ${list.at(-1)}`;
}

function kept(list: number[] | string[]): number[] | string[] {
  return list.slice(0, 2);
}

function firstLong(list: readonly number[] | readonly string[]): number | string | undefined {
  return list.find((value) => String(value).length > 1);
}

function tested(list: number[] | string[]): string {
  const some = list.some((value) => value === 2 || value === "b");
  const every = list.every((value) => typeof value === "string");
  return `${some} ${every} ${list.findIndex((value) => value === "b")} ${list.length}`;
}

function maybe(list?: number[] | string[]): string {
  return list?.join("+") ?? "none";
}

function reversed(list: number[] | string[]): string {
  const same = list.reverse();
  return `${same === list} ${list.join("")}`;
}

function longest<T extends number[] | string[]>(list: T): number {
  return Math.max(...list.map((value) => String(value).length));
}

export function run(): string {
  return [
    described([1, 2.5, 3]), described(["a", "b"]), described([true, false]), described([]),
    kept([1, 2, 3]).join("|"), kept(["x", "y", "z"]).join("|"),
    `${firstLong([1, 22, 3])} ${firstLong(["a", "bb"])} ${firstLong([])}`,
    tested([1, 2]), tested(["a", "b"]), maybe(), maybe([1, 2]), maybe(["p", "q"]),
    reversed([1, 2, 3]), reversed(["a", "b"]), `${longest([1, 100])} ${longest(["four", "six"])}`,
  ].join("\n");
}
