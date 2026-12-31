import { score009, type Item009, Store009, defaults009 } from "./m009";

/** The records of module 10. */
export interface Item010 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind010 = "small" | "medium" | "large";

enum Level010 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score010(item: Item010): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score009({ id: item.id, name: item.name, tags } as Item009);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf010(value: number): Kind010 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store010<T extends Item010 = Item010> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level010 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score010(item), level: Level010.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 10: no item ${id}; ${new Store009().describe(defaults009.id)}`;
    }
    return `${item.name} (${kindOf010(score010(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults010: Readonly<Item010> = { id: 10, name: "m010", tags: ["a", "b"] };
