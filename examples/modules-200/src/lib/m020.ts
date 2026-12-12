import { score015, type Item015 } from "./m015";
import { score019, type Item019 } from "./m019";

/** The records of module 20. */
export interface Item020 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind020 = "small" | "medium" | "large";

export enum Level020 { Low = 1, Mid = 2, High = 3 }

export function score020(item: Item020): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score015({ id: item.id, name: item.name, tags: item.tags } as Item015);
  total += score019({ id: item.id, name: item.name, tags: item.tags } as Item019);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf020(value: number): Kind020 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store020<T extends Item020 = Item020> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level020 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score020(item), level: Level020.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 20: no item ${id}`;
    }
    return `${item.name} (${kindOf020(score020(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults020: Readonly<Item020> = { id: 20, name: "m020", tags: ["a", "b"] };

