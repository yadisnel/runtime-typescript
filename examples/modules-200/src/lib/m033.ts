import { score029, type Item029 } from "./m029";
import { score032, type Item032, Store032, defaults032 } from "./m032";

/** The records of module 33. */
export interface Item033 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind033 = "small" | "medium" | "large";

enum Level033 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score033(item: Item033): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score029({ id: item.id, name: item.name, tags } as Item029);
  total += score032({ id: item.id, name: item.name, tags } as Item032);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf033(value: number): Kind033 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store033<T extends Item033 = Item033> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level033 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score033(item), level: Level033.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 33: no item ${id}; ${new Store032().describe(defaults032.id)}`;
    }
    return `${item.name} (${kindOf033(score033(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults033: Readonly<Item033> = { id: 33, name: "m033", tags: ["a", "b"] };
