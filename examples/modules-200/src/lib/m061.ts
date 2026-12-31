import { score028, type Item028 } from "./m028";
import { score057, type Item057 } from "./m057";
import { score060, type Item060, Store060, defaults060 } from "./m060";

/** The records of module 61. */
export interface Item061 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind061 = "small" | "medium" | "large";

enum Level061 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score061(item: Item061): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score028({ id: item.id, name: item.name, tags } as Item028);
  total += score057({ id: item.id, name: item.name, tags } as Item057);
  total += score060({ id: item.id, name: item.name, tags } as Item060);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf061(value: number): Kind061 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store061<T extends Item061 = Item061> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level061 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score061(item), level: Level061.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 61: no item ${id}; ${new Store060().describe(defaults060.id)}`;
    }
    return `${item.name} (${kindOf061(score061(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults061: Readonly<Item061> = { id: 61, name: "m061", tags: ["a", "b"] };
