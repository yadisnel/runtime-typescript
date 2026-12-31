import { score001, type Item001 } from "./m001";
import { score003, type Item003 } from "./m003";
import { score005, type Item005, Store005, defaults005 } from "./m005";

/** The records of module 6. */
export interface Item006 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind006 = "small" | "medium" | "large";

enum Level006 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score006(item: Item006): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score001({ id: item.id, name: item.name, tags } as Item001);
  total += score003({ id: item.id, name: item.name, tags } as Item003);
  total += score005({ id: item.id, name: item.name, tags } as Item005);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf006(value: number): Kind006 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store006<T extends Item006 = Item006> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level006 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score006(item), level: Level006.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 6: no item ${id}; ${new Store005().describe(defaults005.id)}`;
    }
    return `${item.name} (${kindOf006(score006(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults006: Readonly<Item006> = { id: 6, name: "m006", tags: ["a", "b"] };
