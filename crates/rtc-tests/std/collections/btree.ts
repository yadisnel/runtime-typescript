import { BTreeMap } from "rt:collections";

function listed<T>(items: IteratorObject<T>, shown: (item: T) => string): string {
  const out: string[] = [];
  for (const item of items) {
    out.push(shown(item));
  }
  return out.join(" ");
}

const pair = (entry: [number, string] | undefined): string => (entry === undefined ? "none" : `${entry[0]}${entry[1]}`);

/** Compares a map with an array indexed by the key over operations that a generator of numbers chooses. */
function agrees(steps: number, keys: number): boolean {
  const map = new BTreeMap<number, number>();
  const model: (number | undefined)[] = [];
  for (let i = 0; i < keys; i += 1) {
    model.push(undefined);
  }
  let seed = 3;
  const next = (limit: number): number => {
    seed = (seed * 48271) % 2147483647;
    return seed % limit;
  };
  for (let step = 0; step < steps; step += 1) {
    // It grows for a while and shrinks for another.
    const adds = next(10) < (step % 4000 < 2000 ? 7 : 3);
    const key = next(keys);
    const before = model[key];
    if ((adds ? map.set(key, step) : map.delete(key)) !== before) {
      return false;
    }
    model[key] = adds ? step : undefined;
    if (map.get(key) !== model[key] || map.has(key) !== adds) {
      return false;
    }
    if (step % 5000 === 0 && !isSame(map, model)) {
      return false;
    }
  }
  return isSame(map, model);
}

function isSame(map: BTreeMap<number, number>, model: readonly (number | undefined)[]): boolean {
  const wanted: string[] = [];
  for (let key = 0; key < model.length; key += 1) {
    if (model[key] !== undefined) {
      wanted.push(`${key}=${model[key]}`);
    }
  }
  const shown = (entry: [number, number]): string => `${entry[0]}=${entry[1]}`;
  const above = map.ceiling(model.length / 2);
  const below = map.floor(model.length / 2);
  const isAround = (above === undefined || above[0] >= model.length / 2) && (below?.[0] ?? 0) <= model.length / 2;
  return isAround && `${map.size}` === `${wanted.length}` && listed(map.entries(), shown) === wanted.join(" ");
}

export function run(): string {
  const lines: string[] = [];
  const map = new BTreeMap<number, string>();
  lines.push(`${map.size} ${pair(map.first())} ${pair(map.last())} ${map.delete(1)} ${pair(map.floor(1))}`);
  for (const key of [50, 20, 90, 10, 70, 30]) {
    lines.push(`${map.set(key, "a")}`);
  }
  lines.push(`${map.set(20, "b")} ${map.get(20)} ${map.get(21)} ${map.has(90)} ${map.size}`);
  lines.push(`${pair(map.first())} ${pair(map.last())}`);
  lines.push([5, 10, 25, 90, 95].map((k) => `${pair(map.floor(k))}/${pair(map.ceiling(k))}`).join(" "));
  lines.push(listed(map.range(20, 70), pair));
  lines.push(listed(map.range(20, 70, { inclusiveEnd: true }), pair));
  lines.push(listed(map.range(undefined, 30), pair));
  lines.push(listed(map.range(51), pair));
  lines.push(`[${listed(map.range(70, 20), pair)}]`);
  lines.push(`${listed(map.keys(), (k) => `${k}`)} ${listed(map.values(), (v) => v)}`);
  let seen = "";
  for (const [key] of map) {
    seen += `${key},`;
    map.delete(key);
    if (key === 50) {
      map.set(60, "new");
      map.set(40, "old");
    }
  }
  lines.push(`${seen} ${map.size}`);
  map.clear();
  lines.push(`${map.size} [${listed(map.entries(), pair)}]`);
  const words = new BTreeMap<string, number>((a, b) => (a > b ? -1 : a < b ? 1 : 0));
  for (const word of ["b", "c", "a"]) {
    words.set(word, 1);
  }
  lines.push(listed(words.keys(), (word) => word));
  lines.push(words.keys().filter((word) => word !== "b").toArray().join(""));
  lines.push(`${agrees(100000, 700)} ${agrees(3000, 12)}`);
  return lines.join("\n");
}
