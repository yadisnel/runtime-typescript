import { score056, type Item056 } from "./m056";
import { score079, type Item079, Store079, defaults079 } from "./m079";

/** The records of module 80. */
export interface Item080 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind080 = "small" | "medium" | "large";

enum Level080 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score080(item: Item080): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score056({ id: item.id, name: item.name, tags } as Item056);
  total += score079({ id: item.id, name: item.name, tags } as Item079);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf080(value: number): Kind080 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store080<T extends Item080 = Item080> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level080 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score080(item), level: Level080.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 80: no item ${id}; ${new Store079().describe(defaults079.id)}`;
    }
    return `${item.name} (${kindOf080(score080(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults080: Readonly<Item080> = { id: 80, name: "m080", tags: ["a", "b"] };
