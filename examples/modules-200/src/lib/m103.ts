import { score016, type Item016 } from "./m016";
import { score102, type Item102 } from "./m102";

/** The records of module 103. */
export interface Item103 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind103 = "small" | "medium" | "large";

export enum Level103 { Low = 1, Mid = 2, High = 3 }

export function score103(item: Item103): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score016({ id: item.id, name: item.name, tags: item.tags } as Item016);
  total += score102({ id: item.id, name: item.name, tags: item.tags } as Item102);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf103(value: number): Kind103 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store103<T extends Item103 = Item103> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level103 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score103(item), level: Level103.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 103: no item ${id}`;
    }
    return `${item.name} (${kindOf103(score103(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults103: Readonly<Item103> = { id: 103, name: "m103", tags: ["a", "b"] };

