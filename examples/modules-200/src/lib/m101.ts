import { score004, type Item004 } from "./m004";
import { score007, type Item007 } from "./m007";
import { score100, type Item100, Store100, defaults100 } from "./m100";

/** The records of module 101. */
export interface Item101 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind101 = "small" | "medium" | "large";

enum Level101 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score101(item: Item101): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score004({ id: item.id, name: item.name, tags } as Item004);
  total += score007({ id: item.id, name: item.name, tags } as Item007);
  total += score100({ id: item.id, name: item.name, tags } as Item100);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf101(value: number): Kind101 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store101<T extends Item101 = Item101> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level101 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score101(item), level: Level101.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 101: no item ${id}; ${new Store100().describe(defaults100.id)}`;
    }
    return `${item.name} (${kindOf101(score101(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults101: Readonly<Item101> = { id: 101, name: "m101", tags: ["a", "b"] };
