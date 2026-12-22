import { score000, type Item000 } from "./m000";
import { score002, type Item002 } from "./m002";
import { score004, type Item004, Store004, defaults004 } from "./m004";

/** The records of module 5. */
export interface Item005 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind005 = "small" | "medium" | "large";

enum Level005 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score005(item: Item005): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score000({ id: item.id, name: item.name, tags: item.tags } as Item000);
  total += score002({ id: item.id, name: item.name, tags: item.tags } as Item002);
  total += score004({ id: item.id, name: item.name, tags: item.tags } as Item004);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf005(value: number): Kind005 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store005<T extends Item005 = Item005> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level005 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score005(item), level: Level005.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 5: no item ${id}; ${new Store004().describe(defaults004.id)}`;
    }
    return `${item.name} (${kindOf005(score005(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults005: Readonly<Item005> = { id: 5, name: "m005", tags: ["a", "b"] };
