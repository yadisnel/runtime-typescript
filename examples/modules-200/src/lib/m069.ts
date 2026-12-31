import { score068, type Item068, Store068, defaults068 } from "./m068";

/** The records of module 69. */
export interface Item069 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind069 = "small" | "medium" | "large";

enum Level069 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score069(item: Item069): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score068({ id: item.id, name: item.name, tags } as Item068);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf069(value: number): Kind069 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store069<T extends Item069 = Item069> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level069 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score069(item), level: Level069.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 69: no item ${id}; ${new Store068().describe(defaults068.id)}`;
    }
    return `${item.name} (${kindOf069(score069(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults069: Readonly<Item069> = { id: 69, name: "m069", tags: ["a", "b"] };
