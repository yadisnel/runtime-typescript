import { score082, type Item082 } from "./m082";
import { score095, type Item095, Store095, defaults095 } from "./m095";

/** The records of module 96. */
export interface Item096 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind096 = "small" | "medium" | "large";

enum Level096 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score096(item: Item096): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score082({ id: item.id, name: item.name, tags } as Item082);
  total += score095({ id: item.id, name: item.name, tags } as Item095);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf096(value: number): Kind096 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store096<T extends Item096 = Item096> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level096 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score096(item), level: Level096.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 96: no item ${id}; ${new Store095().describe(defaults095.id)}`;
    }
    return `${item.name} (${kindOf096(score096(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults096: Readonly<Item096> = { id: 96, name: "m096", tags: ["a", "b"] };
