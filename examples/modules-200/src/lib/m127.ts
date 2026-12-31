import { score100, type Item100 } from "./m100";
import { score126, type Item126, Store126, defaults126 } from "./m126";

/** The records of module 127. */
export interface Item127 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind127 = "small" | "medium" | "large";

enum Level127 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score127(item: Item127): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score100({ id: item.id, name: item.name, tags } as Item100);
  total += score126({ id: item.id, name: item.name, tags } as Item126);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf127(value: number): Kind127 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store127<T extends Item127 = Item127> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level127 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score127(item), level: Level127.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 127: no item ${id}; ${new Store126().describe(defaults126.id)}`;
    }
    return `${item.name} (${kindOf127(score127(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults127: Readonly<Item127> = { id: 127, name: "m127", tags: ["a", "b"] };
