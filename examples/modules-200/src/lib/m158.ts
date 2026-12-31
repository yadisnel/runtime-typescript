import { score017, type Item017 } from "./m017";
import { score157, type Item157, Store157, defaults157 } from "./m157";

/** The records of module 158. */
export interface Item158 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind158 = "small" | "medium" | "large";

enum Level158 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score158(item: Item158): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score017({ id: item.id, name: item.name, tags } as Item017);
  total += score157({ id: item.id, name: item.name, tags } as Item157);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf158(value: number): Kind158 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store158<T extends Item158 = Item158> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level158 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score158(item), level: Level158.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 158: no item ${id}; ${new Store157().describe(defaults157.id)}`;
    }
    return `${item.name} (${kindOf158(score158(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults158: Readonly<Item158> = { id: 158, name: "m158", tags: ["a", "b"] };
