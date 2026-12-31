import { score010, type Item010 } from "./m010";
import { score012, type Item012, Store012, defaults012 } from "./m012";

/** The records of module 13. */
export interface Item013 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind013 = "small" | "medium" | "large";

enum Level013 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score013(item: Item013): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score010({ id: item.id, name: item.name, tags } as Item010);
  total += score012({ id: item.id, name: item.name, tags } as Item012);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf013(value: number): Kind013 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store013<T extends Item013 = Item013> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level013 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score013(item), level: Level013.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 13: no item ${id}; ${new Store012().describe(defaults012.id)}`;
    }
    return `${item.name} (${kindOf013(score013(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults013: Readonly<Item013> = { id: 13, name: "m013", tags: ["a", "b"] };
