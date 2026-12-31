import { score088, type Item088 } from "./m088";
import { score090, type Item090 } from "./m090";
import { score115, type Item115 } from "./m115";

/** The records of module 116. */
export interface Item116 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind116 = "small" | "medium" | "large";

enum Level116 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score116(item: Item116): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score088({ id: item.id, name: item.name, tags } as Item088);
  total += score090({ id: item.id, name: item.name, tags } as Item090);
  total += score115({ id: item.id, name: item.name, tags } as Item115);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf116(value: number): Kind116 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store116<T extends Item116 = Item116> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level116 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score116(item), level: Level116.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 116: no item ${id}`;
    }
    return `${item.name} (${kindOf116(score116(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults116: Readonly<Item116> = { id: 116, name: "m116", tags: ["a", "b"] };
