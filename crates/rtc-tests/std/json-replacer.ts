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

/** The text that `make` gives. JavaScript gives `undefined` where rt throws (JD-048). */
function text(make: () => string | undefined): string {
  try {
    return make() ?? "undefined";
  } catch (error) {
    if (error instanceof TypeError && error.code === "ERR_JSON_NO_TEXT") {
      return "undefined";
    }
    throw error;
  }
}

function functions(lines: string[]): void {
  const seen: string[] = [];
  const value = { a: [1, "x"], b: { c: true, d: null }, m: new Money(), n: undefined };
  const same = JSON.stringify(value, (key, held) => {
    seen.push(`${key}:${Array.isArray(held) ? "array" : typeof held}`);
    return held;
  });
  lines.push(text(() => same), seen.join(" "));
  lines.push(text(() => JSON.stringify(value, (key, held) => (typeof held === "number" ? held * 2 : held))));
  lines.push(text(() => JSON.stringify(value, (key, held) => (key === "b" || key === "0" ? undefined : held))));
  lines.push(text(() => JSON.stringify(value, () => undefined)), text(() => JSON.stringify(value, () => "always")));
  lines.push(text(() => JSON.stringify([1], (key, held) => (held === 1 ? { deep: ["one", 2] } : held))));
  lines.push(text(() => JSON.stringify(1, (key, held) => [key, typeof held === "number"].slice(key === "" ? 0 : 2))));
  lines.push(text(() => JSON.stringify(value, (key, held) => (key === "a" ? "A" : held), 2)));
  // A value that comes later is read when its turn comes.
  const late = { first: 1, second: "old" };
  const changed = JSON.stringify(late, (key, held) => {
    if (key === "first") {
      late.second = "new";
    }
    return held;
  });
  lines.push(text(() => changed));
}

function lists(lines: string[]): void {
  const value = { b: 1, a: { a: 2, b: 3, c: 4 }, c: [{ a: 5, d: 6 }], "1": "one", d: "\"" };
  lines.push(text(() => JSON.stringify(value, ["a", "c"])), text(() => JSON.stringify(value, ["c", "a", "c", "none"])));
  lines.push(text(() => JSON.stringify(value, [])), text(() => JSON.stringify(value, [1, "d", 0.5])));
  lines.push(text(() => JSON.stringify([value, 1], ["b"], "-")), text(() => JSON.stringify("text", ["b"])));
  lines.push(text(() => JSON.stringify({ "0": 0, "-4": 2, "0.3": 3, "NaN": 5 }, [-0, -4, 0.3, NaN])));
  lines.push(text(() => JSON.stringify(new Circle(), ["area", "radius"])), text(() => JSON.stringify([new Money()], ["key", "money"])));
  const numbers: (string | number)[] = [1];
  lines.push(text(() => JSON.stringify(value, numbers)));
  lines.push(text(() => JSON.stringify(JSON.parse('{"x": {"y": 1, "x": [2]}, "z": 3}'), ["x", "y"])));
}

function errors(lines: string[]): void {
  const holder: { self: unknown; other: number } = { self: null, other: 1 };
  holder.self = [holder];
  const loops = [
    () => JSON.stringify(holder, (key, held) => held),
    () => JSON.stringify(holder, ["self"]),
    () => JSON.stringify({ a: 1 }, () => holder),
    () => JSON.stringify({ a: 1n }, ["a"]),
  ];
  for (const loop of loops) {
    try {
      lines.push(text(() => loop()));
    } catch (error) {
      lines.push(error instanceof TypeError ? "TypeError" : "another error");
    }
  }
  lines.push(text(() => JSON.stringify(holder, ["other"])));
  lines.push(text(() => JSON.stringify({ a: 1n }, (key, held) => (typeof held === "bigint" ? `${held}n` : held))));
  try {
    JSON.stringify([1], () => {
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
