import { score021, type Item021 } from "./m021";
import { score145, type Item145 } from "./m145";
import { score159, type Item159 } from "./m159";

/** The records of module 160. */
export interface Item160 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind160 = "small" | "medium" | "large";

export enum Level160 { Low = 1, Mid = 2, High = 3 }

export function score160(item: Item160): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score021({ id: item.id, name: item.name, tags: item.tags } as Item021);
  total += score145({ id: item.id, name: item.name, tags: item.tags } as Item145);
  total += score159({ id: item.id, name: item.name, tags: item.tags } as Item159);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf160(value: number): Kind160 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store160<T extends Item160 = Item160> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level160 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score160(item), level: Level160.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 160: no item ${id}`;
    }
    return `${item.name} (${kindOf160(score160(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults160: Readonly<Item160> = { id: 160, name: "m160", tags: ["a", "b"] };

