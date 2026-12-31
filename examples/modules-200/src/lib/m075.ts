import { score073, type Item073 } from "./m073";
import { score074, type Item074, Store074, defaults074 } from "./m074";

/** The records of module 75. */
export interface Item075 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind075 = "small" | "medium" | "large";

enum Level075 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score075(item: Item075): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score073({ id: item.id, name: item.name, tags } as Item073);
  total += score074({ id: item.id, name: item.name, tags } as Item074);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf075(value: number): Kind075 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store075<T extends Item075 = Item075> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level075 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score075(item), level: Level075.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 75: no item ${id}; ${new Store074().describe(defaults074.id)}`;
    }
    return `${item.name} (${kindOf075(score075(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults075: Readonly<Item075> = { id: 75, name: "m075", tags: ["a", "b"] };
