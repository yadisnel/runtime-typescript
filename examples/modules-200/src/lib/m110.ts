import { score012, type Item012 } from "./m012";
import { score109, type Item109 } from "./m109";

/** The records of module 110. */
export interface Item110 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind110 = "small" | "medium" | "large";

enum Level110 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score110(item: Item110): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score012({ id: item.id, name: item.name, tags } as Item012);
  total += score109({ id: item.id, name: item.name, tags } as Item109);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf110(value: number): Kind110 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store110<T extends Item110 = Item110> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level110 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score110(item), level: Level110.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 110: no item ${id}`;
    }
    return `${item.name} (${kindOf110(score110(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults110: Readonly<Item110> = { id: 110, name: "m110", tags: ["a", "b"] };
