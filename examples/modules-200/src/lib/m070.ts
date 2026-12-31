import { score001, type Item001 } from "./m001";
import { score069, type Item069, Store069, defaults069 } from "./m069";

/** The records of module 70. */
export interface Item070 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind070 = "small" | "medium" | "large";

enum Level070 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score070(item: Item070): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score001({ id: item.id, name: item.name, tags } as Item001);
  total += score069({ id: item.id, name: item.name, tags } as Item069);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf070(value: number): Kind070 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store070<T extends Item070 = Item070> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level070 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score070(item), level: Level070.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 70: no item ${id}; ${new Store069().describe(defaults069.id)}`;
    }
    return `${item.name} (${kindOf070(score070(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults070: Readonly<Item070> = { id: 70, name: "m070", tags: ["a", "b"] };
