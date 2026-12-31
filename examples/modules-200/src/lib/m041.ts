import { score040, type Item040, Store040, defaults040 } from "./m040";

/** The records of module 41. */
export interface Item041 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind041 = "small" | "medium" | "large";

enum Level041 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score041(item: Item041): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score040({ id: item.id, name: item.name, tags } as Item040);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf041(value: number): Kind041 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store041<T extends Item041 = Item041> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level041 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score041(item), level: Level041.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 41: no item ${id}; ${new Store040().describe(defaults040.id)}`;
    }
    return `${item.name} (${kindOf041(score041(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults041: Readonly<Item041> = { id: 41, name: "m041", tags: ["a", "b"] };
