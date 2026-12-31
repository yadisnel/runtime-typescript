import { score141, type Item141 } from "./m141";
import { score146, type Item146, Store146, defaults146 } from "./m146";

/** The records of module 147. */
export interface Item147 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind147 = "small" | "medium" | "large";

enum Level147 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score147(item: Item147): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score141({ id: item.id, name: item.name, tags } as Item141);
  total += score146({ id: item.id, name: item.name, tags } as Item146);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf147(value: number): Kind147 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store147<T extends Item147 = Item147> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level147 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score147(item), level: Level147.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 147: no item ${id}; ${new Store146().describe(defaults146.id)}`;
    }
    return `${item.name} (${kindOf147(score147(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults147: Readonly<Item147> = { id: 147, name: "m147", tags: ["a", "b"] };
