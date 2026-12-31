import { score057, type Item057 } from "./m057";
import { score129, type Item129, Store129, defaults129 } from "./m129";

/** The records of module 130. */
export interface Item130 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind130 = "small" | "medium" | "large";

enum Level130 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score130(item: Item130): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score057({ id: item.id, name: item.name, tags } as Item057);
  total += score129({ id: item.id, name: item.name, tags } as Item129);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf130(value: number): Kind130 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store130<T extends Item130 = Item130> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level130 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score130(item), level: Level130.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 130: no item ${id}; ${new Store129().describe(defaults129.id)}`;
    }
    return `${item.name} (${kindOf130(score130(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults130: Readonly<Item130> = { id: 130, name: "m130", tags: ["a", "b"] };
