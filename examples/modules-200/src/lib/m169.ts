import { score168, type Item168, Store168, defaults168 } from "./m168";

/** The records of module 169. */
export interface Item169 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind169 = "small" | "medium" | "large";

enum Level169 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score169(item: Item169): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score168({ id: item.id, name: item.name, tags } as Item168);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf169(value: number): Kind169 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store169<T extends Item169 = Item169> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level169 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score169(item), level: Level169.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 169: no item ${id}; ${new Store168().describe(defaults168.id)}`;
    }
    return `${item.name} (${kindOf169(score169(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults169: Readonly<Item169> = { id: 169, name: "m169", tags: ["a", "b"] };
