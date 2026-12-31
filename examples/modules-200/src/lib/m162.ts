import { score161, type Item161, Store161, defaults161 } from "./m161";

/** The records of module 162. */
export interface Item162 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind162 = "small" | "medium" | "large";

enum Level162 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score162(item: Item162): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score161({ id: item.id, name: item.name, tags } as Item161);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf162(value: number): Kind162 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store162<T extends Item162 = Item162> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level162 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score162(item), level: Level162.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 162: no item ${id}; ${new Store161().describe(defaults161.id)}`;
    }
    return `${item.name} (${kindOf162(score162(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults162: Readonly<Item162> = { id: 162, name: "m162", tags: ["a", "b"] };
