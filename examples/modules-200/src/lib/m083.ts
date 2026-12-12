import { score002, type Item002 } from "./m002";
import { score010, type Item010 } from "./m010";
import { score082, type Item082 } from "./m082";

/** The records of module 83. */
export interface Item083 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind083 = "small" | "medium" | "large";

export enum Level083 { Low = 1, Mid = 2, High = 3 }

export function score083(item: Item083): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score002({ id: item.id, name: item.name, tags: item.tags } as Item002);
  total += score010({ id: item.id, name: item.name, tags: item.tags } as Item010);
  total += score082({ id: item.id, name: item.name, tags: item.tags } as Item082);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf083(value: number): Kind083 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store083<T extends Item083 = Item083> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level083 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score083(item), level: Level083.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 83: no item ${id}`;
    }
    return `${item.name} (${kindOf083(score083(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults083: Readonly<Item083> = { id: 83, name: "m083", tags: ["a", "b"] };

