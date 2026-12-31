import { score004, type Item004 } from "./m004";
import { score043, type Item043 } from "./m043";

/** The records of module 44. */
export interface Item044 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind044 = "small" | "medium" | "large";

enum Level044 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score044(item: Item044): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score004({ id: item.id, name: item.name, tags } as Item004);
  total += score043({ id: item.id, name: item.name, tags } as Item043);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf044(value: number): Kind044 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store044<T extends Item044 = Item044> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level044 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score044(item), level: Level044.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 44: no item ${id}`;
    }
    return `${item.name} (${kindOf044(score044(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults044: Readonly<Item044> = { id: 44, name: "m044", tags: ["a", "b"] };
