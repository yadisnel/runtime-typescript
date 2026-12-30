// A `Map` of arrays beside others of tuples: those whose elements never go in the arrays are no `Map` of them.

interface Text {
  readonly kind: "text";
  readonly text: string;
}

interface Count {
  readonly kind: "count";
  readonly count: number;
}

type Part = Text | Count;

class Point {
  constructor(readonly x: number) {}
}

const lines: string[] = [];

function counted(parts: ReadonlyMap<string, readonly Part[]>, name: string): string {
  const found = parts.get(name);
  const lengths = [...parts.values()].map((one) => one.length);
  parts.forEach((one, key) => {
    lines.push(`${key} has ${one.length}`);
  });
  for (const one of parts.values()) {
    lines.push(one.map((part) => part.kind).join());
  }
  for (const [key, one] of parts) {
    lines.push(`${key}: ${one.length}`);
  }
  return `${found?.length ?? "none"} of ${lengths.join()}`;
}

function points(all: ReadonlyMap<string, readonly Point[]>): number {
  return all.get("a")?.[0]?.x ?? -1;
}

/** No other `Map` of the program is one of these. */
function flags(all: ReadonlyMap<string, readonly boolean[]> | undefined): number {
  return all?.get("a")?.length ?? 0;
}

export function run(): string {
  const text: Text = { kind: "text", text: "a" };
  const parts = new Map<string, readonly Part[]>([["one", [text, { kind: "count", count: 1 }]], ["none", []]]);
  const pairs = new Map<string, [Text, Text]>([["pair", [text, text]]]);
  const named = new Map<string, [string, number]>([["name", ["c", 1]]]);
  const places = new Map<string, [Point, Point]>([["a", [new Point(1), new Point(2)]]]);
  lines.push(counted(parts, "one"), counted(parts, "two"), counted(pairs, "pair"));
  lines.push(`${points(places)} ${flags(undefined)}`);
  for (const [first, second] of named.values()) {
    lines.push(`${first}${second}`);
  }
  lines.push(`${named.get("name")?.[0] ?? "none"} ${pairs.get("pair")?.[1].text ?? "none"}`);
  return lines.join("\n");
}
