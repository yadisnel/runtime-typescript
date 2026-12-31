import { score028, type Item028 } from "./m028";
import { score080, type Item080 } from "./m080";
import { score088, type Item088, Store088, defaults088 } from "./m088";

/** The records of module 89. */
export interface Item089 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind089 = "small" | "medium" | "large";

enum Level089 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score089(item: Item089): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score028({ id: item.id, name: item.name, tags } as Item028);
  total += score080({ id: item.id, name: item.name, tags } as Item080);
  total += score088({ id: item.id, name: item.name, tags } as Item088);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf089(value: number): Kind089 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store089<T extends Item089 = Item089> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level089 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score089(item), level: Level089.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 89: no item ${id}; ${new Store088().describe(defaults088.id)}`;
    }
    return `${item.name} (${kindOf089(score089(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults089: Readonly<Item089> = { id: 89, name: "m089", tags: ["a", "b"] };
