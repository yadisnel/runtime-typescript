import { score001, type Item001 } from "./m001";
import { score004, type Item004 } from "./m004";
import { score010, type Item010, Store010, defaults010 } from "./m010";

/** The records of module 11. */
export interface Item011 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind011 = "small" | "medium" | "large";

enum Level011 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score011(item: Item011): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score001({ id: item.id, name: item.name, tags } as Item001);
  total += score004({ id: item.id, name: item.name, tags } as Item004);
  total += score010({ id: item.id, name: item.name, tags } as Item010);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf011(value: number): Kind011 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store011<T extends Item011 = Item011> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level011 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score011(item), level: Level011.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 11: no item ${id}; ${new Store010().describe(defaults010.id)}`;
    }
    return `${item.name} (${kindOf011(score011(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults011: Readonly<Item011> = { id: 11, name: "m011", tags: ["a", "b"] };
