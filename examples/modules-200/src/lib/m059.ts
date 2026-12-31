import { score058, type Item058, Store058, defaults058 } from "./m058";

/** The records of module 59. */
export interface Item059 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind059 = "small" | "medium" | "large";

enum Level059 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score059(item: Item059): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score058({ id: item.id, name: item.name, tags } as Item058);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf059(value: number): Kind059 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store059<T extends Item059 = Item059> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level059 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score059(item), level: Level059.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 59: no item ${id}; ${new Store058().describe(defaults058.id)}`;
    }
    return `${item.name} (${kindOf059(score059(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults059: Readonly<Item059> = { id: 59, name: "m059", tags: ["a", "b"] };
