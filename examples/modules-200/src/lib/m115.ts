import { score018, type Item018 } from "./m018";
import { score051, type Item051 } from "./m051";
import { score114, type Item114, Store114, defaults114 } from "./m114";

/** The records of module 115. */
export interface Item115 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind115 = "small" | "medium" | "large";

enum Level115 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score115(item: Item115): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score018({ id: item.id, name: item.name, tags } as Item018);
  total += score051({ id: item.id, name: item.name, tags } as Item051);
  total += score114({ id: item.id, name: item.name, tags } as Item114);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf115(value: number): Kind115 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store115<T extends Item115 = Item115> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level115 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score115(item), level: Level115.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 115: no item ${id}; ${new Store114().describe(defaults114.id)}`;
    }
    return `${item.name} (${kindOf115(score115(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults115: Readonly<Item115> = { id: 115, name: "m115", tags: ["a", "b"] };
