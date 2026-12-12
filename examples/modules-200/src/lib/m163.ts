import { score162, type Item162 } from "./m162";

/** The records of module 163. */
export interface Item163 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind163 = "small" | "medium" | "large";

export enum Level163 { Low = 1, Mid = 2, High = 3 }

export function score163(item: Item163): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score162({ id: item.id, name: item.name, tags: item.tags } as Item162);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf163(value: number): Kind163 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store163<T extends Item163 = Item163> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level163 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score163(item), level: Level163.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 163: no item ${id}`;
    }
    return `${item.name} (${kindOf163(score163(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults163: Readonly<Item163> = { id: 163, name: "m163", tags: ["a", "b"] };

