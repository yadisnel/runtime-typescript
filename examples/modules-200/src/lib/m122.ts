import { score041, type Item041 } from "./m041";
import { score121, type Item121, Store121, defaults121 } from "./m121";

/** The records of module 122. */
export interface Item122 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind122 = "small" | "medium" | "large";

enum Level122 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score122(item: Item122): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score041({ id: item.id, name: item.name, tags } as Item041);
  total += score121({ id: item.id, name: item.name, tags } as Item121);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf122(value: number): Kind122 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store122<T extends Item122 = Item122> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level122 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score122(item), level: Level122.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 122: no item ${id}; ${new Store121().describe(defaults121.id)}`;
    }
    return `${item.name} (${kindOf122(score122(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults122: Readonly<Item122> = { id: 122, name: "m122", tags: ["a", "b"] };
