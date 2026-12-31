import { score086, type Item086 } from "./m086";
import { score099, type Item099, Store099, defaults099 } from "./m099";

/** The records of module 100. */
export interface Item100 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind100 = "small" | "medium" | "large";

enum Level100 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score100(item: Item100): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score086({ id: item.id, name: item.name, tags } as Item086);
  total += score099({ id: item.id, name: item.name, tags } as Item099);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf100(value: number): Kind100 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store100<T extends Item100 = Item100> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level100 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score100(item), level: Level100.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 100: no item ${id}; ${new Store099().describe(defaults099.id)}`;
    }
    return `${item.name} (${kindOf100(score100(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults100: Readonly<Item100> = { id: 100, name: "m100", tags: ["a", "b"] };
