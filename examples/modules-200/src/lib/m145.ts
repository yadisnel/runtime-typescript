import { score011, type Item011 } from "./m011";
import { score144, type Item144, Store144, defaults144 } from "./m144";

/** The records of module 145. */
export interface Item145 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind145 = "small" | "medium" | "large";

enum Level145 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score145(item: Item145): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score011({ id: item.id, name: item.name, tags } as Item011);
  total += score144({ id: item.id, name: item.name, tags } as Item144);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf145(value: number): Kind145 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store145<T extends Item145 = Item145> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level145 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score145(item), level: Level145.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 145: no item ${id}; ${new Store144().describe(defaults144.id)}`;
    }
    return `${item.name} (${kindOf145(score145(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults145: Readonly<Item145> = { id: 145, name: "m145", tags: ["a", "b"] };
