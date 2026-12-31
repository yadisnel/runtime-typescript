import { score033, type Item033 } from "./m033";
import { score169, type Item169 } from "./m169";
import { score170, type Item170, Store170, defaults170 } from "./m170";

/** The records of module 171. */
export interface Item171 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind171 = "small" | "medium" | "large";

enum Level171 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score171(item: Item171): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score033({ id: item.id, name: item.name, tags } as Item033);
  total += score169({ id: item.id, name: item.name, tags } as Item169);
  total += score170({ id: item.id, name: item.name, tags } as Item170);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf171(value: number): Kind171 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store171<T extends Item171 = Item171> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level171 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score171(item), level: Level171.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 171: no item ${id}; ${new Store170().describe(defaults170.id)}`;
    }
    return `${item.name} (${kindOf171(score171(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults171: Readonly<Item171> = { id: 171, name: "m171", tags: ["a", "b"] };
