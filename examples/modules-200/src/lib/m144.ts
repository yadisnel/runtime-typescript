import { score057, type Item057 } from "./m057";
import { score125, type Item125 } from "./m125";
import { score143, type Item143 } from "./m143";

/** The records of module 144. */
export interface Item144 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind144 = "small" | "medium" | "large";

export enum Level144 { Low = 1, Mid = 2, High = 3 }

export function score144(item: Item144): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  total += score057({ id: item.id, name: item.name, tags: item.tags } as Item057);
  total += score125({ id: item.id, name: item.name, tags: item.tags } as Item125);
  total += score143({ id: item.id, name: item.name, tags: item.tags } as Item143);
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf144(value: number): Kind144 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store144<T extends Item144 = Item144> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level144 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score144(item), level: Level144.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 144: no item ${id}`;
    }
    return `${item.name} (${kindOf144(score144(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults144: Readonly<Item144> = { id: 144, name: "m144", tags: ["a", "b"] };

