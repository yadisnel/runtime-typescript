import { score118, type Item118, Store118, defaults118 } from "./m118";

/** The records of module 119. */
export interface Item119 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind119 = "small" | "medium" | "large";

enum Level119 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score119(item: Item119): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score118({ id: item.id, name: item.name, tags } as Item118);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf119(value: number): Kind119 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store119<T extends Item119 = Item119> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level119 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score119(item), level: Level119.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 119: no item ${id}; ${new Store118().describe(defaults118.id)}`;
    }
    return `${item.name} (${kindOf119(score119(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults119: Readonly<Item119> = { id: 119, name: "m119", tags: ["a", "b"] };
