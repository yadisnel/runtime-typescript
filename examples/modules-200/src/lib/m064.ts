import { score005, type Item005 } from "./m005";
import { score063, type Item063 } from "./m063";

/** The records of module 64. */
export interface Item064 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind064 = "small" | "medium" | "large";

export enum Level064 { Low = 1, Mid = 2, High = 3 }

export function score064(item: Item064): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score005({ id: item.id, name: item.name, tags: item.tags } as Item005);
  total += score063({ id: item.id, name: item.name, tags: item.tags } as Item063);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf064(value: number): Kind064 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store064<T extends Item064 = Item064> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level064 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score064(item), level: Level064.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 64: no item ${id}`;
    }
    return `${item.name} (${kindOf064(score064(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults064: Readonly<Item064> = { id: 64, name: "m064", tags: ["a", "b"] };

