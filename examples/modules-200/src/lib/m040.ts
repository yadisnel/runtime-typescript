import { score032, type Item032 } from "./m032";
import { score039, type Item039, Store039, defaults039 } from "./m039";

/** The records of module 40. */
export interface Item040 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind040 = "small" | "medium" | "large";

enum Level040 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score040(item: Item040): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score032({ id: item.id, name: item.name, tags } as Item032);
  total += score039({ id: item.id, name: item.name, tags } as Item039);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf040(value: number): Kind040 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store040<T extends Item040 = Item040> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level040 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score040(item), level: Level040.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 40: no item ${id}; ${new Store039().describe(defaults039.id)}`;
    }
    return `${item.name} (${kindOf040(score040(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults040: Readonly<Item040> = { id: 40, name: "m040", tags: ["a", "b"] };
