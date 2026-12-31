import { score034, type Item034, Store034, defaults034 } from "./m034";

/** The records of module 35. */
export interface Item035 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind035 = "small" | "medium" | "large";

enum Level035 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score035(item: Item035): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score034({ id: item.id, name: item.name, tags } as Item034);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf035(value: number): Kind035 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store035<T extends Item035 = Item035> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level035 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score035(item), level: Level035.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 35: no item ${id}; ${new Store034().describe(defaults034.id)}`;
    }
    return `${item.name} (${kindOf035(score035(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults035: Readonly<Item035> = { id: 35, name: "m035", tags: ["a", "b"] };
