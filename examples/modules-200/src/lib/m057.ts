import { score030, type Item030 } from "./m030";
import { score056, type Item056, Store056, defaults056 } from "./m056";

/** The records of module 57. */
export interface Item057 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind057 = "small" | "medium" | "large";

enum Level057 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score057(item: Item057): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score030({ id: item.id, name: item.name, tags } as Item030);
  total += score056({ id: item.id, name: item.name, tags } as Item056);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf057(value: number): Kind057 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store057<T extends Item057 = Item057> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level057 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score057(item), level: Level057.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 57: no item ${id}; ${new Store056().describe(defaults056.id)}`;
    }
    return `${item.name} (${kindOf057(score057(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults057: Readonly<Item057> = { id: 57, name: "m057", tags: ["a", "b"] };
