import { score107, type Item107 } from "./m107";
import { score122, type Item122, Store122, defaults122 } from "./m122";

/** The records of module 123. */
export interface Item123 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind123 = "small" | "medium" | "large";

enum Level123 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score123(item: Item123): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score107({ id: item.id, name: item.name, tags } as Item107);
  total += score122({ id: item.id, name: item.name, tags } as Item122);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf123(value: number): Kind123 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store123<T extends Item123 = Item123> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level123 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score123(item), level: Level123.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 123: no item ${id}; ${new Store122().describe(defaults122.id)}`;
    }
    return `${item.name} (${kindOf123(score123(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults123: Readonly<Item123> = { id: 123, name: "m123", tags: ["a", "b"] };
