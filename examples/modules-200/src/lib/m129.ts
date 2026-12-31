import { score107, type Item107 } from "./m107";
import { score128, type Item128, Store128, defaults128 } from "./m128";

/** The records of module 129. */
export interface Item129 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind129 = "small" | "medium" | "large";

enum Level129 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score129(item: Item129): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score107({ id: item.id, name: item.name, tags } as Item107);
  total += score128({ id: item.id, name: item.name, tags } as Item128);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf129(value: number): Kind129 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store129<T extends Item129 = Item129> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level129 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score129(item), level: Level129.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 129: no item ${id}; ${new Store128().describe(defaults128.id)}`;
    }
    return `${item.name} (${kindOf129(score129(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults129: Readonly<Item129> = { id: 129, name: "m129", tags: ["a", "b"] };
