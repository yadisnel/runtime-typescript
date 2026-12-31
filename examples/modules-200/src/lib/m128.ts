import { score043, type Item043 } from "./m043";
import { score091, type Item091 } from "./m091";
import { score127, type Item127 } from "./m127";

/** The records of module 128. */
export interface Item128 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind128 = "small" | "medium" | "large";

enum Level128 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score128(item: Item128): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score043({ id: item.id, name: item.name, tags } as Item043);
  total += score091({ id: item.id, name: item.name, tags } as Item091);
  total += score127({ id: item.id, name: item.name, tags } as Item127);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf128(value: number): Kind128 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store128<T extends Item128 = Item128> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level128 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score128(item), level: Level128.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 128: no item ${id}`;
    }
    return `${item.name} (${kindOf128(score128(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults128: Readonly<Item128> = { id: 128, name: "m128", tags: ["a", "b"] };
