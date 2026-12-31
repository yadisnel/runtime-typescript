import { score007, type Item007, Store007, defaults007 } from "./m007";

/** The records of module 8. */
export interface Item008 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind008 = "small" | "medium" | "large";

enum Level008 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score008(item: Item008): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score007({ id: item.id, name: item.name, tags } as Item007);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf008(value: number): Kind008 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store008<T extends Item008 = Item008> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level008 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score008(item), level: Level008.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 8: no item ${id}; ${new Store007().describe(defaults007.id)}`;
    }
    return `${item.name} (${kindOf008(score008(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults008: Readonly<Item008> = { id: 8, name: "m008", tags: ["a", "b"] };
