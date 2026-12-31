import { score020, type Item020 } from "./m020";
import { score094, type Item094, Store094, defaults094 } from "./m094";

/** The records of module 95. */
export interface Item095 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind095 = "small" | "medium" | "large";

enum Level095 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score095(item: Item095): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score020({ id: item.id, name: item.name, tags } as Item020);
  total += score094({ id: item.id, name: item.name, tags } as Item094);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf095(value: number): Kind095 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store095<T extends Item095 = Item095> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level095 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score095(item), level: Level095.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 95: no item ${id}; ${new Store094().describe(defaults094.id)}`;
    }
    return `${item.name} (${kindOf095(score095(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults095: Readonly<Item095> = { id: 95, name: "m095", tags: ["a", "b"] };
