import { parse, stringify$2, stringify$3 } from "./rt:lang/json.ts";

class Money {
  amount = 5;
  toJSON(key: string): unknown {
    return { money: this.amount, key };
  }
}

class Circle {
  radius = 2;
  get area(): number {
    return this.radius * this.radius * 3;
  }
}

function text(value: string | undefined): string {
  return value === undefined ? "undefined" : value;
}

function functions(lines: string[]): void {
  const seen: string[] = [];
  const value = { a: [1, "x"], b: { c: true, d: null }, m: new Money(), n: undefined };
  const same = stringify$2(value, (key, held) => {
    seen.push(`${key}:${Array.isArray(held) ? "array" : typeof held}`);
    return held;
  });
  lines.push(text(same), seen.join(" "));
  lines.push(text(stringify$2(value, (key, held) => (typeof held === "number" ? held * 2 : held))));
  lines.push(text(stringify$2(value, (key, held) => (key === "b" || key === "0" ? undefined : held))));
  lines.push(text(stringify$2(value, () => undefined)), text(stringify$2(value, () => "always")));
  lines.push(text(stringify$2([1], (key, held) => (held === 1 ? { deep: ["one", 2] } : held))));
  lines.push(text(stringify$2(1, (key, held) => [key, typeof held === "number"].slice(key === "" ? 0 : 2))));
  lines.push(text(stringify$3(value, (key, held) => (key === "a" ? "A" : held), 2)));
  // A value that comes later is read when its turn comes.
  const late = { first: 1, second: "old" };
  const changed = stringify$2(late, (key, held) => {
    if (key === "first") {
      late.second = "new";
    }
    return held;
  });
  lines.push(text(changed));
}

function lists(lines: string[]): void {
  const value = { b: 1, a: { a: 2, b: 3, c: 4 }, c: [{ a: 5, d: 6 }], "1": "one", d: "\"" };
  lines.push(text(stringify$2(value, ["a", "c"])), text(stringify$2(value, ["c", "a", "c", "none"])));
  lines.push(text(stringify$2(value, [])), text(stringify$2(value, [1, "d", 0.5])));
  lines.push(text(stringify$3([value, 1], ["b"], "-")), text(stringify$2("text", ["b"])));
  lines.push(text(stringify$2({ "0": 0, "-4": 2, "0.3": 3, "NaN": 5 }, [-0, -4, 0.3, NaN])));
  lines.push(text(stringify$2(new Circle(), ["area", "radius"])), text(stringify$2([new Money()], ["key", "money"])));
  const numbers: (string | number)[] = [1];
  lines.push(text(stringify$2(value, numbers)));
  lines.push(text(stringify$2(parse('{"x": {"y": 1, "x": [2]}, "z": 3}'), ["x", "y"])));
}

function errors(lines: string[]): void {
  const holder: { self: unknown; other: number } = { self: null, other: 1 };
  holder.self = [holder];
  const loops = [
    () => stringify$2(holder, (key, held) => held),
    () => stringify$2(holder, ["self"]),
    () => stringify$2({ a: 1 }, () => holder),
    () => stringify$2({ a: 1n }, ["a"]),
  ];
  for (const loop of loops) {
    try {
      lines.push(text(loop()));
    } catch (error) {
      lines.push(error instanceof TypeError ? "TypeError" : "another error");
    }
  }
  lines.push(text(stringify$2(holder, ["other"])));
  lines.push(text(stringify$2({ a: 1n }, (key, held) => (typeof held === "bigint" ? `${held}n` : held))));
  try {
    stringify$2([1], () => {
      throw new RangeError("mine");
    });
  } catch (error) {
    lines.push(error instanceof RangeError ? error.message : "another error");
  }
}

export function run(): string {
  const lines: string[] = [];
  functions(lines);
  lists(lines);
  errors(lines);
  return lines.join("\n");
}
