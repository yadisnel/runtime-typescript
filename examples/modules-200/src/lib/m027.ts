import { score025, type Item025 } from "./m025";
import { score026, type Item026, Store026, defaults026 } from "./m026";

/** The records of module 27. */
export interface Item027 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind027 = "small" | "medium" | "large";

enum Level027 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score027(item: Item027): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score025({ id: item.id, name: item.name, tags } as Item025);
  total += score026({ id: item.id, name: item.name, tags } as Item026);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf027(value: number): Kind027 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store027<T extends Item027 = Item027> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level027 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score027(item), level: Level027.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 27: no item ${id}; ${new Store026().describe(defaults026.id)}`;
    }
    return `${item.name} (${kindOf027(score027(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults027: Readonly<Item027> = { id: 27, name: "m027", tags: ["a", "b"] };
