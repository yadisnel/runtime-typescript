// Classes that extend a class of the library: what they inherit, what they override and what they add.

class Counter extends Map<string, number> {
  override get(key: string): number {
    return super.get(key) ?? 0;
  }

  add(key: string): this {
    return this.set(key, this.get(key) + 1);
  }

  get total(): number {
    let sum = 0;
    for (const count of this.values()) {
      sum += count;
    }
    return sum;
  }
}

class Recent<K, V> extends Map<K, V> {
  names: string[] = [];

  constructor(private readonly limit: number, entries?: Iterable<readonly [K, V]>) {
    super();
    for (const [key, value] of entries ?? []) {
      this.set(key, value);
    }
  }

  override set(key: K, value: V): this {
    this.names.push(`${key}`);
    this.delete(key);
    if (this.size >= this.limit) {
      for (const oldest of this.keys()) {
        this.delete(oldest);
        break;
      }
    }
    return super.set(key, value);
  }
}

class Tags extends Set<string> {
  override add(tag: string): this {
    return super.add(tag.toLowerCase());
  }

  sorted(): string[] {
    return [...this].sort();
  }
}

class Weighted extends Counter {
  constructor(readonly weight: number) {
    super([["base", 10]]);
  }

  override get total(): number {
    return super.total * this.weight;
  }
}

class Day extends Date {
  constructor(year: number, month: number, day: number) {
    super(Date.UTC(year, month - 1, day));
  }

  next(): Day {
    return new Day(this.getUTCFullYear(), this.getUTCMonth() + 1, this.getUTCDate() + 1);
  }

  override toString(): string {
    return this.toISOString().slice(0, 10);
  }
}

function sizeOf(map: Map<string, number>): string {
  return `${map.size} ${map.get("missing")} ${[...map.keys()].join("")}`;
}

function counters(): string {
  const counter = new Counter([["a", 2]]).add("b").add("a").add("c");
  counter.set("z", 5).add("z");
  const plain = new Counter();
  return [counter.total, counter.get("a"), counter.get("no"), plain.size, sizeOf(counter), counter instanceof Map,
    counter instanceof Counter, new Map<string, number>() instanceof Counter].join(" ");
}

function recents(): string {
  const recent = new Recent<number, string>(2, [[1, "one"], [2, "two"]]);
  recent.set(1, "uno").set(3, "three");
  const texts = [...recent].map(([key, value]) => `${key}=${value}`);
  return `${texts.join()} ${recent.names.join("")} ${recent.has(2)} ${recent.get(3)?.length}`;
}

function tags(): string {
  const tags = new Tags(["Rust", "b"]).add("A").add("a");
  const both = tags.union(new Set(["z"]));
  return `${tags.sorted().join()} ${tags.has("rust")} ${both.size} ${both instanceof Tags}`;
}

function weighted(): string {
  const value = new Weighted(3).add("x");
  const seen: Counter = value;
  return `${value.total} ${seen.total} ${sizeOf(seen)} ${seen instanceof Weighted}`;
}

function days(): string {
  const day = new Day(2024, 2, 28);
  const date: Date = day.next();
  return `${day} ${date} ${day < date} ${date.getTime() - day.getTime()} ${date instanceof Day}`;
}

export function run(): string {
  return [counters(), recents(), tags(), weighted(), days()].join("\n");
}
