import { score028, type Item028, Store028, defaults028 } from "./m028";

/** The records of module 29. */
export interface Item029 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind029 = "small" | "medium" | "large";

enum Level029 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score029(item: Item029): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score028({ id: item.id, name: item.name, tags } as Item028);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf029(value: number): Kind029 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store029<T extends Item029 = Item029> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level029 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score029(item), level: Level029.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 29: no item ${id}; ${new Store028().describe(defaults028.id)}`;
    }
    return `${item.name} (${kindOf029(score029(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults029: Readonly<Item029> = { id: 29, name: "m029", tags: ["a", "b"] };
