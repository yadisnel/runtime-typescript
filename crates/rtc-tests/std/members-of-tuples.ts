// @filename: main.ts
// The members of an array, called on a tuple (019 FR-017): they work on its elements.

const WAYS = ["earlier", "later"] as const;

function pair(): [string, number] {
  return ["a", 1];
}

function either(isPair: boolean): [string, number] | string[] {
  const list: string[] = ["x", "y", "z"];
  return isPair ? ["p", 2] : list;
}

function lastOf<T extends readonly [string, boolean]>(tuple: T): string {
  return tuple.map((value) => (typeof value === "boolean" ? "flag" : value)).join("/");
}

export function run(): string {
  const p = pair();
  const all: string[] = [];
  all.push(...WAYS.map((way) => way.toUpperCase()));
  const [first, ...rest] = p.concat("b");
  const found = WAYS.find((way) => way.startsWith("l"));
  let shown = "";
  p.forEach((value, at) => {
    shown += `${at}:${typeof value};`;
  });
  return [
    all.join("+"),
    `${first} ${rest.length} ${found ?? "none"} ${shown}`,
    `${p.includes(1)} ${p.indexOf("a")} ${p.indexOf(7)} ${p.slice(1).join()} ${WAYS.some((way) => way === "later")}`,
    `${p.reduce<number>((sum, value) => sum + `${value}`.length, 0)} ${WAYS.join("|")} ${p.at(-1) ?? "none"}`,
    `${either(true).join("-")} ${either(false).join("-")} ${either(true).at(1) === 2}`,
    lastOf(["t", true]),
    [...p.entries()].map(([at, value]) => `${at}${value}`).join(),
    `${p.map((value) => `${value}`).filter((text) => text !== "a").length} ${p[0]} ${p.length}`,
  ].join("\n");
}
