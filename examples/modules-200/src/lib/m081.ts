import { score080, type Item080, Store080, defaults080 } from "./m080";

/** The records of module 81. */
export interface Item081 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind081 = "small" | "medium" | "large";

enum Level081 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score081(item: Item081): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score080({ id: item.id, name: item.name, tags } as Item080);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf081(value: number): Kind081 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store081<T extends Item081 = Item081> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level081 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score081(item), level: Level081.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 81: no item ${id}; ${new Store080().describe(defaults080.id)}`;
    }
    return `${item.name} (${kindOf081(score081(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults081: Readonly<Item081> = { id: 81, name: "m081", tags: ["a", "b"] };
