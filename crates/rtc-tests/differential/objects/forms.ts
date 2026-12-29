// Literals, spreads, patterns, optional properties and the functions of `Object`.

interface Settings {
  name: string;
  size?: number;
  nested?: { deep?: { value: string | null } };
}

const LAST = "b";
const FIRST = "a";
const calls: string[] = [];

function called(name: string): string {
  calls.push(name);
  return name;
}

function read({ name, size = 10, nested: { deep } = {} }: Settings): string {
  return `${name} ${size} ${deep?.value ?? "none"} ${deep?.value?.length}`;
}

function widths(...all: Settings[]): string {
  return all.map(read).join("; ");
}

export function run(): string {
  const base: Settings = { name: "base", size: 1 };
  const lines = [widths(base, { ...base, name: "copy" }, { name: "deep", nested: { deep: { value: "abc" } } })];
  const made = { [LAST]: called("1"), [FIRST]: called("2"), 10: "ten", 2: "two" };
  lines.push(calls.join(), Object.keys(made).join(), JSON.stringify(made));
  const { name, ...rest } = { name: "x", one: 1, two: [2] };
  lines.push(name, JSON.stringify(rest));
  rest.two.push(3);
  const copy = structuredClone(rest);
  copy.two.push(4);
  lines.push(JSON.stringify([rest, copy]), JSON.stringify(Object.entries(rest)));
  lines.push(JSON.stringify([...new Map([["z", 1], ["a", 2], ["z", 3]])]));
  const optional: Settings = { name: "optional" };
  lines.push(`${"size" in optional} ${optional.size} ${Object.hasOwn(base, "size")}`);
  optional.size ??= 5;
  optional.size += 2;
  lines.push(JSON.stringify(optional));
  const counts = new Map<string, number>();
  for (const letter of "mississippi") {
    counts.set(letter, (counts.get(letter) ?? 0) + 1);
  }
  lines.push(JSON.stringify([...counts]), [...counts.values()].join(), `${Object.is(NaN, NaN)} ${Object.is(0, -0)}`);
  const [first, , third = "default", ...others] = ["a", "b"];
  lines.push(`${first} ${third} ${others.length}`);
  let [left, right] = [1, 2];
  [left, right] = [right, left];
  lines.push(`${left} ${right} ${JSON.stringify({ ...{ a: 1, b: 2 }, ...{ b: 3 } })}`);
  return lines.join("\n");
}

console.log(run());
