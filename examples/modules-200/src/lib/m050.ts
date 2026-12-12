import { score041, type Item041 } from "./m041";
import { score049, type Item049 } from "./m049";

/** The records of module 50. */
export interface Item050 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind050 = "small" | "medium" | "large";

export enum Level050 { Low = 1, Mid = 2, High = 3 }

export function score050(item: Item050): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score041({ id: item.id, name: item.name, tags: item.tags } as Item041);
  total += score049({ id: item.id, name: item.name, tags: item.tags } as Item049);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf050(value: number): Kind050 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store050<T extends Item050 = Item050> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level050 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score050(item), level: Level050.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 50: no item ${id}`;
    }
    return `${item.name} (${kindOf050(score050(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults050: Readonly<Item050> = { id: 50, name: "m050", tags: ["a", "b"] };

