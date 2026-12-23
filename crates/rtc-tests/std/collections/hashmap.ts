import { HashMap } from "rt:collections";

function sorted<T extends string | number>(items: Iterable<T>): string {
  const out: string[] = [];
  for (const item of items) {
    out.push(`${item}`);
  }
  return out.sort().join(" ");
}

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.code}` : "another error";
  }
}

/** Compares a map with a `Map` over operations that a generator of numbers chooses. */
function agrees(steps: number, keys: number): boolean {
  const map = new HashMap<number, number>();
  const model = new Map<number, number>();
  let seed = 11;
  const next = (limit: number): number => {
    seed = (seed * 48271) % 2147483647;
    return seed % limit;
  };
  for (let step = 0; step < steps; step += 1) {
    // It grows for a while and shrinks for another.
    const adds = next(10) < (step % 8000 < 4000 ? 7 : 3);
    const key = next(keys);
    const before = model.get(key);
    if ((adds ? map.set(key, step) : map.delete(key)) !== before) {
      return false;
    }
    if (adds) {
      model.set(key, step);
    } else {
      model.delete(key);
    }
    if (map.get(key) !== model.get(key) || map.has(key) !== adds || `${map.size}` !== `${model.size}`) {
      return false;
    }
  }
  let left = model.size;
  for (const [key, value] of map) {
    left -= model.get(key) === value ? 1 : 0;
  }
  return left === 0;
}

function changes(): string[] {
  const map = new HashMap<string, number>([["a", 1], ["b", 2], ["a", 3]]);
  const lines = [`${map.size} ${map.get("a")} ${map.get("c")} ${map.getOr("c", 9)} ${map.getOr("b", 9)}`];
  lines.push(`${map.set("a", 4)} ${map.set("c", 5)} ${map.delete("b")} ${map.delete("b")} ${map.has("b")}`);
  const visits = new HashMap<string, number>();
  for (let i = 0; i < 3; i += 1) {
    visits.update("/a", (n = 0) => n + 1);
  }
  lines.push(`${visits.get("/a")} ${visits.getOrInsert("/a", () => 7)} ${visits.getOrInsert("/b", () => 7)}`);
  // A function that changes the map on the way.
  const value = visits.update("/c", () => {
    visits.clear();
    return visits.getOrInsert("/d", () => 1);
  });
  lines.push(`${value} ${sorted(visits.keys())}`);
  return lines;
}

function walks(): string[] {
  const map = HashMap.withCapacity<number, string>(20);
  for (let i = 1; i <= 9; i += 1) {
    map.set(i, `v${i}`);
  }
  const lines = [sorted(map.keys()), sorted(map.values()), sorted(map.entries().map(([k, v]) => `${k}${v}`))];
  let seen = 0;
  for (const [key] of map) {
    seen += key;
    if (key % 3 === 0) {
      map.delete(key);
    }
  }
  lines.push(`${seen} ${sorted(map.keys())}`);
  map.retain((k, v) => k > 2 && v !== "v5");
  let all = 0;
  map.forEach((v, k) => {
    all += v === `v${k}` ? k : 0;
  });
  const copy = map.toMap();
  lines.push(`${sorted(map.keys())} ${all} ${copy.size} ${copy.get(4)}`);
  map.clear();
  lines.push(`${map.size} ${map.has(4)} [${sorted(map.keys())}] ${map.set(4, "x")} ${map.get(4)}`);
  return lines;
}

export function run(): string {
  const limits = `${thrown(() => HashMap.withCapacity<string, number>(-1))} ${thrown(() => new HashMap<string, number>().reserve(-1))}`;
  return [...changes(), ...walks(), limits, `${agrees(100000, 900)} ${agrees(4000, 5)}`].join("\n");
}
