// Maps and sets whose types come from where they go.
interface Index {
  readonly names: Map<string, number>;
  tags?: Set<string>;
}

class Registry {
  private readonly byName: Map<string, number[]> = new Map();
  readonly seen: Set<number> = new Set();

  add(name: string, value: number): this {
    const list = this.byName.get(name) ?? [];
    list.push(value);
    this.byName.set(name, list);
    this.seen.add(value);
    return this;
  }

  text(): string {
    return [...this.byName].map(([name, list]) => `${name}=${list.join("+")}`).join(" ");
  }
}

function make(): Map<string, number> {
  return new Map();
}

function count(words: readonly string[], into: Map<string, number> = new Map()): Map<string, number> {
  for (const word of words) {
    into.set(word, (into.get(word) ?? 0) + 1);
  }
  return into;
}

export function run(): string {
  const empty: Map<string, number> = new Map();
  empty.set("a", 1);
  const index: Index = { names: new Map([["b", 2]]), tags: new Set() };
  index.tags?.add("t");
  const readonly: ReadonlyMap<string, number> = count(["x", "y", "x"], make());
  const registry = new Registry().add("p", 1).add("q", 2).add("p", 3);
  const nested: Map<string, Map<string, Set<number>>> = new Map([["n", new Map([["m", new Set([1, 2])]])]]);
  return [
    `${empty.size} ${empty.get("a")}`,
    `${index.names.get("b")} ${index.tags?.has("t")}`,
    [...readonly.entries()].map(([word, times]) => `${word}${times}`).join(","),
    `${registry.text()} ${registry.seen.size}`,
    `${nested.get("n")?.get("m")?.size}`,
  ].join("\n");
}
