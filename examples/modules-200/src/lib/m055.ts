import { score034, type Item034 } from "./m034";
import { score043, type Item043 } from "./m043";
import { score054, type Item054 } from "./m054";

/** The records of module 55. */
export interface Item055 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind055 = "small" | "medium" | "large";

export enum Level055 { Low = 1, Mid = 2, High = 3 }

export function score055(item: Item055): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score034({ id: item.id, name: item.name, tags: item.tags } as Item034);
  total += score043({ id: item.id, name: item.name, tags: item.tags } as Item043);
  total += score054({ id: item.id, name: item.name, tags: item.tags } as Item054);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf055(value: number): Kind055 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store055<T extends Item055 = Item055> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level055 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score055(item), level: Level055.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 55: no item ${id}`;
    }
    return `${item.name} (${kindOf055(score055(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults055: Readonly<Item055> = { id: 55, name: "m055", tags: ["a", "b"] };

