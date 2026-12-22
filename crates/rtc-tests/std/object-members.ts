interface Named {
  readonly name: string;
}

interface Settings {
  depth: number;
  label?: string;
  width?: number;
}

class Base {
  first = 1;
  #hidden = 5;
  sum(): number {
    return this.first + this.#hidden;
  }
}

class Derived extends Base {
  second = "two";
}

function listed(value: unknown): string {
  return `${Array.isArray(value)}`;
}

function names(value: Named): string {
  return Object.keys(value).join(",");
}

function count<T extends object>(value: T): number {
  return Object.keys(value).length;
}

export function run(): string {
  const lines: string[] = [];
  const point = { y: 2, x: 1 };
  lines.push(Object.keys(point).join(",") + " " + Object.values(point).join(","));
  for (const [name, value] of Object.entries(point)) {
    lines.push(`${name}=${value}`);
  }
  const mixed = { b: "text", 10: true, a: 3, 2: null };
  lines.push(Object.keys(mixed).join(",") + " " + Object.values(mixed).map(String).join(","));
  const wider = { name: "n", extra: 4 };
  lines.push(names(wider) + " " + names({ name: "alone" }));
  const settings: Settings = { depth: 1 };
  lines.push(Object.keys(settings).join(","));
  settings.label = "l";
  lines.push(Object.keys(settings).join(","));
  const bases: Base[] = [new Base(), new Derived()];
  lines.push(bases.map((base) => `${Object.keys(base).join(",")}/${base.sum()}`).join(" "));
  lines.push(`${count([4, 5])} ${count(point)} ${count({})}`);
  lines.push(Object.keys(["a", "b"]).join(",") + " " + Object.values("hé€").join(","));
  const pair: [string, number] = ["k", 7];
  lines.push(Object.entries(pair).map(([at, held]) => `${at}:${held}`).join(" "));
  lines.push(`${Object.hasOwn(point, "x")} ${Object.hasOwn(point, "z")} ${Object.hasOwn(settings, "width")}`);
  lines.push(`${Object.hasOwn(pair, "length")} ${Object.hasOwn(["a"], 0)} ${Object.hasOwn(point, "length")}`);
  const lists: (number | number[])[] = [1, [2, 3], 4];
  lines.push(`${lists.filter(Array.isArray).length} ${lists.map(Array.isArray).join(",")}`);
  lines.push([[1], pair, "text", point, null, 5, undefined].map(listed).join(","));
  lines.push([point, { y: 0, x: 0 }].map(Object.keys).join(";"));
  const frozen = Object.freeze({ kept: 1 });
  lines.push(`${frozen.kept} ${Object.values(frozen).length}`);
  return lines.join("\n");
}
