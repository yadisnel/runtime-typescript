import { score100, type Item100 } from "./m100";
import { score131, type Item131, Store131, defaults131 } from "./m131";

/** The records of module 132. */
export interface Item132 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind132 = "small" | "medium" | "large";

enum Level132 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score132(item: Item132): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score100({ id: item.id, name: item.name, tags } as Item100);
  total += score131({ id: item.id, name: item.name, tags } as Item131);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf132(value: number): Kind132 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store132<T extends Item132 = Item132> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level132 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score132(item), level: Level132.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 132: no item ${id}; ${new Store131().describe(defaults131.id)}`;
    }
    return `${item.name} (${kindOf132(score132(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults132: Readonly<Item132> = { id: 132, name: "m132", tags: ["a", "b"] };
