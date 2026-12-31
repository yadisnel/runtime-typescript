import { score032, type Item032 } from "./m032";
import { score038, type Item038 } from "./m038";

/** The records of module 39. */
export interface Item039 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind039 = "small" | "medium" | "large";

enum Level039 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score039(item: Item039): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score032({ id: item.id, name: item.name, tags } as Item032);
  total += score038({ id: item.id, name: item.name, tags } as Item038);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf039(value: number): Kind039 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store039<T extends Item039 = Item039> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level039 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score039(item), level: Level039.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 39: no item ${id}`;
    }
    return `${item.name} (${kindOf039(score039(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults039: Readonly<Item039> = { id: 39, name: "m039", tags: ["a", "b"] };
