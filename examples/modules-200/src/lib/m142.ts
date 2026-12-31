import { score051, type Item051 } from "./m051";
import { score141, type Item141, Store141, defaults141 } from "./m141";

/** The records of module 142. */
export interface Item142 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind142 = "small" | "medium" | "large";

enum Level142 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score142(item: Item142): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score051({ id: item.id, name: item.name, tags } as Item051);
  total += score141({ id: item.id, name: item.name, tags } as Item141);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf142(value: number): Kind142 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store142<T extends Item142 = Item142> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level142 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score142(item), level: Level142.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 142: no item ${id}; ${new Store141().describe(defaults141.id)}`;
    }
    return `${item.name} (${kindOf142(score142(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults142: Readonly<Item142> = { id: 142, name: "m142", tags: ["a", "b"] };
